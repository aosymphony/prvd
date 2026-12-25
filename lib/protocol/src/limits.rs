//! THE LIMITS OF AN EXTERNAL CALL: what one provider program may take —
//! CPU, memory, processes, the network — enforced by the kernel, not by the
//! program's good will. The program runs in a TRANSIENT SYSTEMD SCOPE
//! (`systemd-run --scope`, the caller's manager: `--user` for an account,
//! the system's for root) with `CPUQuota`, `MemoryMax` and `TasksMax`, in
//! the slice wlen governs when the host names one (`aoload-<class>.slice`:
//! wlen's caps apply above the call's own); and WITHOUT A NETWORK unless
//! the contribution declares `network: true` — a new network namespace of
//! its own (`unshare --net --map-root-user`: only a loopback that is down).
//!
//! Both wrappers exec the program, so the host's SIGTERM and SIGKILL reach
//! the program itself (the deadline and the grace of [`crate::call`]).
//! Declared limits that cannot be enforced (no `systemd-run`, no
//! `unshare`) refuse the call — it never runs unlimited.

use serde::{Deserialize, Serialize};

/// The limits of one contribution (`limits:` of the manifest part).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    /// CPU time as a percentage of one CPU (`50` = half a CPU, `200` = two).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_percent: Option<u32>,
    /// Memory: bytes with a unit — `512M`, `2G`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory: Option<String>,
    /// Processes and threads at most.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tasks: Option<u32>,
    /// The program reaches the network (a provider of a remote system); false: no network at all.
    #[serde(default)]
    pub network: bool,
}

impl Limits {
    /// The rules: a CPU share 1–6400 %, memory `<n>[K|M|G|T]` of at least 1M, tasks ≥ 1.
    pub fn validate(&self) -> Result<(), String> {
        if let Some(c) = self.cpu_percent {
            if c == 0 || c > 6400 {
                return Err(format!("limits.cpu_percent {c}: 1 to 6400 (percent of one CPU)"));
            }
        }
        if let Some(m) = &self.memory {
            let b = bytes(m).ok_or_else(|| format!("limits.memory `{m}`: a size — 512M, 2G"))?;
            if b < 1 << 20 {
                return Err(format!("limits.memory `{m}`: at least 1M"));
            }
        }
        if self.tasks == Some(0) {
            return Err("limits.tasks: at least 1".into());
        }
        Ok(())
    }

    /// The systemd properties of the scope.
    pub fn properties(&self) -> Vec<String> {
        let mut p = Vec::new();
        if let Some(c) = self.cpu_percent {
            p.push(format!("CPUQuota={c}%"));
        }
        if let Some(m) = &self.memory {
            p.push(format!("MemoryMax={}", bytes(m).unwrap_or(0)));
            p.push("MemorySwapMax=0".into());
        }
        if let Some(t) = self.tasks {
            p.push(format!("TasksMax={t}"));
        }
        p
    }
}

/// `512M` → bytes (K, M, G, T are powers of 1024; a bare number is bytes).
pub fn bytes(s: &str) -> Option<u64> {
    let t = s.trim();
    let (num, mul) = match t.chars().last()? {
        'K' | 'k' => (&t[..t.len() - 1], 1u64 << 10),
        'M' | 'm' => (&t[..t.len() - 1], 1 << 20),
        'G' | 'g' => (&t[..t.len() - 1], 1 << 30),
        'T' | 't' => (&t[..t.len() - 1], 1 << 40),
        _ => (t, 1),
    };
    num.parse::<u64>().ok().filter(|n| *n > 0)?.checked_mul(mul)
}

/// Where the scope goes and which manager makes it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Placement {
    /// The slice wlen governs (`aoload-providers.slice`); None = the manager's default.
    pub slice: Option<String>,
    /// The user's manager (`--user`); false = the system's (root).
    pub user: bool,
}

impl Placement {
    /// The caller's own manager: the system's for root, else the user's.
    pub fn of_caller(slice: Option<String>) -> Self {
        #[cfg(unix)]
        let user = unsafe { libc::geteuid() } != 0;
        #[cfg(not(unix))]
        let user = true;
        Placement { slice, user }
    }
}

/// The command line that runs `program args…` within `limits`:
/// `systemd-run … --scope … -- [unshare --net --map-root-user --] program args…`.
/// No limit and the network allowed: the program itself.
pub fn wrap(program: &str, args: &[String], limits: &Limits, at: &Placement) -> Result<(String, Vec<String>), String> {
    limits.validate()?;
    let props = limits.properties();
    if props.is_empty() && limits.network {
        return Ok((program.to_string(), args.to_vec()));
    }
    let mut argv: Vec<String> = Vec::new();
    if !props.is_empty() {
        if at.user {
            argv.push("--user".into());
        }
        argv.extend(["--scope", "--quiet", "--collect"].map(String::from));
        if let Some(s) = &at.slice {
            if !s.ends_with(".slice") || s.contains('/') || s.starts_with('-') {
                return Err(format!("slice `{s}`: a slice unit name (aoload-providers.slice)"));
            }
            argv.push(format!("--slice={s}"));
        }
        for p in props {
            argv.push("--property".into());
            argv.push(p);
        }
        argv.push("--".into());
    }
    let mut tail: Vec<String> = Vec::new();
    if !limits.network {
        tail.extend(["--net", "--map-root-user", "--"].map(String::from));
    }
    let (head, mut rest) = if argv.is_empty() {
        ("unshare".to_string(), tail)
    } else {
        if !limits.network {
            argv.push("unshare".into());
            argv.extend(tail);
        }
        ("systemd-run".to_string(), argv)
    };
    rest.push(program.to_string());
    rest.extend(args.iter().cloned());
    Ok((head, rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn the_command_line_per_limit() {
        let none = Limits { network: true, ..Limits::default() };
        assert_eq!(wrap("/p", &s(&["a"]), &none, &Placement::default()).unwrap(), ("/p".into(), s(&["a"])));
        let offline = Limits::default();
        assert_eq!(wrap("/p", &[], &offline, &Placement::default()).unwrap(), ("unshare".into(), s(&["--net", "--map-root-user", "--", "/p"])));
        let all = Limits { cpu_percent: Some(50), memory: Some("256M".into()), tasks: Some(32), network: false };
        let (h, a) = wrap("/p", &s(&["x"]), &all, &Placement { slice: Some("aoload-providers.slice".into()), user: true }).unwrap();
        assert_eq!(h, "systemd-run");
        assert_eq!(
            a,
            s(&[
                "--user", "--scope", "--quiet", "--collect", "--slice=aoload-providers.slice", "--property", "CPUQuota=50%", "--property", "MemoryMax=268435456", "--property", "MemorySwapMax=0", "--property", "TasksMax=32", "--", "unshare", "--net",
                "--map-root-user", "--", "/p", "x"
            ])
        );
        let online = Limits { network: true, ..all.clone() };
        let (_, a) = wrap("/p", &[], &online, &Placement::default()).unwrap();
        assert!(!a.contains(&"unshare".to_string()) && !a.contains(&"--user".to_string()));
        assert!(wrap("/p", &[], &all, &Placement { slice: Some("../x".into()), user: true }).is_err());
    }

    #[test]
    fn what_does_not_hold() {
        for bad in [Limits { cpu_percent: Some(0), ..Limits::default() }, Limits { memory: Some("12".into()), ..Limits::default() }, Limits { memory: Some("lots".into()), ..Limits::default() }, Limits { tasks: Some(0), ..Limits::default() }] {
            assert!(bad.validate().is_err(), "{bad:?}");
        }
        assert_eq!(bytes("2G"), Some(2 << 30));
        assert_eq!(bytes("0M"), None);
        let y: Result<Limits, _> = serde_json::from_str(r#"{"cpu":"50%"}"#);
        assert!(y.is_err(), "unknown keys are refused");
    }

    /// The scope is real where the user's manager answers: the program sees
    /// its own memory limit, and without the network it reaches nothing.
    #[test]
    fn the_kernel_enforces_them_where_systemd_runs() {
        let probe = std::process::Command::new("systemd-run").args(["--user", "--scope", "--quiet", "--collect", "--", "true"]).output();
        if !probe.map(|o| o.status.success()).unwrap_or(false) {
            eprintln!("SKIP: no user systemd manager here");
            return;
        }
        let l = Limits { memory: Some("64M".into()), tasks: Some(16), network: false, ..Limits::default() };
        let script = "cat /sys/fs/cgroup$(cut -d: -f3 /proc/self/cgroup)/memory.max; echo interfaces=$(grep -c : /proc/net/dev)";
        let (h, a) = wrap("sh", &s(&["-c", script]), &l, &Placement::of_caller(None)).unwrap();
        let out = std::process::Command::new(h).args(a).output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        if !out.status.success() && String::from_utf8_lossy(&out.stderr).contains("unshare") {
            eprintln!("SKIP: no user namespaces here");
            return;
        }
        assert!(text.contains(&(64u64 << 20).to_string()), "{text} {}", String::from_utf8_lossy(&out.stderr));
        assert!(text.contains("interfaces=1"), "only the loopback: {text}");
    }
}
