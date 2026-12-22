//! TELL SOMEBODY: a lifecycle transition — a provider suspended, resumed,
//! deactivated, activated, or a probe that turns it degraded or ready — goes
//! to the shared notifier, family ntfr (`aoex ntfr send` through
//! `fndn_prim::call::ntfr`: `AO_NOTIFY_BIN`, else ntfr's binary by the
//! fleet's one search order), which routes it by
//! `$AO_HOME/config/prvd/notify.toml` over `$AO_HOME/config/ntfr/notify.toml`.
//! A process call, not a linked crate (prvd depends on no family): a host
//! without the notifier notifies nobody, and a notification never fails the
//! transition. `AO_PRVD_NOTIFY=off` switches it off. The events are declared
//! in `specs/events/provider.yaml` (`ao.prvd.provider.<verb>`).

use fndn_prim::call::ntfr;

use crate::AuditLine;

/// The notifier event of a transition: `prvd.provider.<suspended|resumed|
/// deactivated|activated|degraded|ready>` and its severity.
pub fn event_of(line: &AuditLine) -> Option<(String, &'static str)> {
    let (what, sev) = match (line.verb.as_str(), line.to.as_str()) {
        ("suspend", _) => ("suspended", "warning"),
        ("resume", _) => ("resumed", "info"),
        ("deactivate", _) => ("deactivated", "warning"),
        ("activate", _) => ("activated", "info"),
        ("probe", "probe failed") => ("degraded", "error"),
        ("probe", "ready") if line.from == "probe failed" => ("ready", "info"),
        _ => return None,
    };
    Some((format!("prvd.provider.{what}"), sev))
}

/// The notifier's notice of a transition (`fndn_prim::call::ntfr`).
pub fn notice(line: &AuditLine) -> Option<ntfr::Notice> {
    let (event, sev) = event_of(line)?;
    let title = format!("prvd: {} {} in {} ({} → {})", line.provider, event.rsplit('.').next().unwrap_or(""), line.family, line.from, line.to);
    let mut n = ntfr::Notice::new(event, sev, title).text(&line.reason);
    for (k, v) in [("provider", line.provider.as_str()), ("family", line.family.as_str()), ("by", line.by.as_str()), ("from", line.from.as_str()), ("to", line.to.as_str())] {
        if !v.is_empty() {
            n.fields.push((k.to_string(), v.to_string()));
        }
    }
    if line.verb == "resume" || (line.verb == "probe" && line.to == "ready") {
        n.action = Some("resolve".into());
    }
    Some(n)
}

/// The arguments of `aoex-ntfr` for a transition.
pub fn args(line: &AuditLine) -> Option<Vec<String>> {
    notice(line).map(|n| n.args())
}

fn off() -> bool {
    std::env::var("AO_PRVD_NOTIFY").is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "off" | "no" | "false" | "0"))
}

/// Tell the notifier about a transition; what went wrong is returned as a
/// line to report, never an error of the transition.
pub fn send(line: &AuditLine) -> Option<String> {
    if off() {
        return None;
    }
    let n = notice(line)?;
    said(&n, &ntfr::send(&n))
}

/// What went wrong with a notice, as one line: a notifier that refused
/// (its stderr), one that did not answer, one not there where somebody is
/// to be told; nothing when it was sent or nobody is to be told.
fn said(n: &ntfr::Notice, sent: &ntfr::Sent) -> Option<String> {
    match sent {
        ntfr::Sent::Answered(r) if r.success => None,
        ntfr::Sent::Answered(r) => Some(format!("notify {}: not sent — {}", n.event, r.stderr)),
        other => other.lines(n, ntfr::Style::default()).into_iter().next(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// MAKE A FILE THIS TEST WROTE RUNNABLE, without "Text file busy": a file
    /// written by this process is, for a moment, open for writing in every child
    /// another test's thread forks just then (the descriptor is closed at that
    /// child's exec, not at its fork) — and running a file someone holds open for
    /// writing is ETXTBSY. So the file that is run is a fresh copy a child process
    /// (`install`) writes and this process only renames into place: no process of
    /// this test ever holds the executable open for writing.
    fn make_executable(path: impl AsRef<std::path::Path>) {
        let path = path.as_ref();
        let mut fresh = path.as_os_str().to_owned();
        fresh.push(".fresh");
        let st = std::process::Command::new("install").args(["-m", "755"]).arg(path).arg(&fresh).status().expect("run install");
        assert!(st.success(), "install {} failed", path.display());
        std::fs::rename(&fresh, path).unwrap();
    }

    fn line(verb: &str, from: &str, to: &str) -> AuditLine {
        AuditLine { at: 1, by: "bs29".into(), family: "prot".into(), provider: "vmware".into(), verb: verb.into(), from: from.into(), to: to.into(), reason: "vCenter upgrade".into(), until: None }
    }

    #[test]
    fn transitions_become_notices() {
        assert_eq!(event_of(&line("suspend", "active", "suspended")), Some(("prvd.provider.suspended".into(), "warning")));
        assert_eq!(event_of(&line("resume", "suspended", "active")).unwrap().0, "prvd.provider.resumed");
        assert_eq!(event_of(&line("probe", "ready", "probe failed")), Some(("prvd.provider.degraded".into(), "error")));
        assert_eq!(event_of(&line("probe", "probe failed", "ready")).unwrap().0, "prvd.provider.ready");
        assert_eq!(event_of(&line("probe", "unprobed", "ready")), None, "a first good probe is no news");
        let a = args(&line("suspend", "active", "suspended")).unwrap();
        assert!(a.windows(2).any(|w| w[0] == "--field" && w[1] == "provider=vmware"));
        assert!(a.windows(2).any(|w| w[0] == "--text" && w[1] == "vCenter upgrade"));
        assert!(!a.contains(&"--action".to_string()));
        let r = args(&line("resume", "suspended", "active")).unwrap();
        assert!(r.windows(2).any(|w| w[0] == "--action" && w[1] == "resolve"));
    }

    #[test]
    fn the_notifier_is_called_with_the_notice() {
        let d = tempfile::tempdir().unwrap();
        let bin = d.path().join("ntfr");
        let log = d.path().join("argv");
        std::fs::write(&bin, format!("#!/bin/sh\necho \"$@\" > {}\n", log.display())).unwrap();
        make_executable(&bin);
        // not through AO_NOTIFY_BIN: the variable is process-wide, and the
        // transitions of tests running beside this one would call it too
        let n = notice(&line("deactivate", "active", "deactivated")).unwrap();
        let sent = ntfr::send_by(fndn_prim::call::Call::program(&bin).args(n.args()), ntfr::DEFAULT_TIMEOUT);
        assert_eq!(said(&n, &sent), None);
        let argv = std::fs::read_to_string(&log).unwrap();
        assert!(argv.contains("send --output json --event prvd.provider.deactivated --severity warning"), "{argv}");
    }

    /// THE DIFFERENTIAL CHECK of the migration onto `call::ntfr`: the old
    /// argv of every transition and the old failure line against the new.
    mod differential {
        use super::*;
        use fndn_prim::fixtures::{assert_divergences, ntfr_payload, seeds, Gen};

        fn old_args(line: &AuditLine) -> Option<Vec<String>> {
            let (event, sev) = event_of(line)?;
            let title = format!("prvd: {} {} in {} ({} → {})", line.provider, event.rsplit('.').next().unwrap_or(""), line.family, line.from, line.to);
            let mut a: Vec<String> = ["send", "--output", "json", "--event", &event, "--severity", sev, "--title", &title].iter().map(|s| s.to_string()).collect();
            if !line.reason.is_empty() {
                a.extend(["--text".into(), line.reason.clone()]);
            }
            for (k, v) in [("provider", line.provider.as_str()), ("family", line.family.as_str()), ("by", line.by.as_str()), ("from", line.from.as_str()), ("to", line.to.as_str())] {
                if !v.is_empty() {
                    a.extend(["--field".into(), format!("{k}={v}")]);
                }
            }
            if line.verb == "resume" || (line.verb == "probe" && line.to == "ready") {
                a.extend(["--action".into(), "resolve".into()]);
            }
            Some(a)
        }

        fn gen_line(seed: &str) -> AuditLine {
            let mut g = Gen::new(seed);
            let verb = ["suspend", "resume", "deactivate", "activate", "probe", "edit"][g.below(6)];
            let to = ["probe failed", "ready", "active", ""][g.below(4)];
            let from = ["probe failed", "unprobed", "suspended", ""][g.below(4)];
            AuditLine { at: 1, by: g.word(), family: g.word(), provider: g.word(), verb: verb.into(), from: from.into(), to: to.into(), reason: g.word(), until: None }
        }

        #[test]
        fn the_argv_is_the_old_one() {
            assert_divergences("family-call", "op/prvd lifecycle notify.rs", &seeds(800), |s| old_args(&gen_line(s)), |s| args(&gen_line(s)), &[]);
            assert_divergences("family-call", "op/prvd lifecycle notify.rs", &seeds(800), |s| old_args(&gen_line(s)).map(|a| ntfr_payload(&a)), |s| args(&gen_line(s)).map(|a| ntfr_payload(&a)), &[]);
        }

        #[test]
        fn the_failure_line_is_the_old_one() {
            // the old call: exit 0 → nothing; else `notify <event>: not sent — <stderr>` (stdout unread)
            let n = ntfr::Notice::new("prvd.provider.suspended", "warning", "t");
            assert_divergences(
                "family-call",
                "op/prvd lifecycle notify.rs",
                &seeds(600),
                |s| {
                    let (ok, _, err) = Gen::new(s).ntfr_answer();
                    (!ok).then(|| format!("notify prvd.provider.suspended: not sent — {}", String::from_utf8_lossy(&err).trim()))
                },
                |s| {
                    let (ok, out, err) = Gen::new(s).ntfr_answer();
                    said(&n, &ntfr::Sent::Answered(ntfr::Reply::read(ok, &out, &err)))
                },
                &[],
            );
        }
    }
}
