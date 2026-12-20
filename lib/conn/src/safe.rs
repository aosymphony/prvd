//! `safe://` IN A CONNECTION — a connection's `<field>_ref` may name the
//! estate's secret store (`password_ref: safe://bao/kv/ao/connections/ssh/host1#password`,
//! written by `aoex safe move secrets`). It is read through safe's
//! resolver, the `aoex-safe` binary (`aoex-safe resolve ref --reference <reference>
//! --family prvd`): the store from the estate's backends, AO's policy for
//! this account, safe's audit line — the value over a pipe. prvd-conn links
//! no store driver and no policy code. The reference grammar and the
//! resolver's marker are the fleet's (`fndn_prim::secret`: `SecretRef`,
//! `RESOLVING_ENV`, semantics owned by safe).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::{ConnError, Secret};

/// Set for safe's resolver and what it starts: no reference resolved again
/// (the fleet's marker, `fndn_prim::secret::RESOLVING_ENV`).
pub use fndn_prim::secret::RESOLVING_ENV;
/// The resolver's binary (else `AO_PLUGIN_DIR`, beside this program, PATH).
pub const BIN_ENV: &str = "AO_SAFE_BIN";

/// Is this value one `safe://` reference (the whole value, no blank in it)?
/// The fleet's grammar (`fndn_prim::secret::SecretRef::parse`): a
/// `safe://<backend>/<path>#<field>` without a blank and without a `..`
/// segment.
pub fn is_ref(v: &str) -> bool {
    matches!(fndn_prim::secret::SecretRef::parse(v), Ok(fndn_prim::secret::SecretRef::Safe(_)))
}

fn safe_bin() -> Result<PathBuf, String> {
    if let Some(b) = std::env::var(BIN_ENV).ok().filter(|b| !b.trim().is_empty()) {
        let p = PathBuf::from(&b);
        return if p.is_file() { Ok(p) } else { Err(format!("{BIN_ENV}={b} is no file")) };
    }
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(d) = std::env::var_os("AO_PLUGIN_DIR").filter(|d| !d.is_empty()) {
        dirs.push(PathBuf::from(d));
    }
    if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        dirs.push(d);
    }
    if let Some(path) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&path));
    }
    dirs.into_iter()
        .map(|d| d.join("aoex-safe"))
        .find(|p| p.is_file())
        .ok_or_else(|| format!("no aoex-safe ({BIN_ENV}, AO_PLUGIN_DIR, beside this program, PATH) — a safe:// reference is read through safe (aoex.sh install safe)"))
}

/// READ a `safe://` reference through safe's resolver.
pub fn read(reference: &str, what: &str) -> Result<Secret, ConnError> {
    let reference = reference.trim();
    if std::env::var_os(RESOLVING_ENV).is_some_and(|v| !v.is_empty()) {
        return Err(ConnError::Unsupported(format!("{reference}: a secret read for safe's own resolver cannot be another safe:// reference (it would wait on itself)")));
    }
    let bin = safe_bin().map_err(ConnError::Unsupported)?;
    let out = Command::new(&bin)
        .args(["resolve", "ref", "--reference", reference, "--family", "prvd", "--reason", what])
        .env(RESOLVING_ENV, "1")
        // checked as the account this process runs as, not as a step
        .env_remove("AO_ACCESS_TOKEN")
        .env_remove("AO_ACCESS_ONCE")
        .env_remove("AO_ACCESS_CALLER")
        .env_remove("AO_OUTPUT")
        .env_remove("AO_MODE")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| ConnError::Unsupported(format!("{}: {e}", bin.display())))?;
    let mut bytes = out.stdout;
    if !out.status.success() {
        zeroize::Zeroize::zeroize(&mut bytes);
        let e = String::from_utf8_lossy(&out.stderr);
        let e = e.trim().trim_start_matches("aoex safe: ").trim_start_matches("aoex-safe: ");
        return Err(ConnError::Invalid(if e.is_empty() { format!("{reference}: aoex-safe exit {}", out.status.code().unwrap_or(-1)) } else { e.to_string() }));
    }
    let text = match String::from_utf8(bytes) {
        Ok(t) => t,
        Err(e) => {
            let mut b = e.into_bytes();
            zeroize::Zeroize::zeroize(&mut b);
            return Err(ConnError::Invalid(format!("{reference}: the value is no UTF-8 text")));
        }
    };
    let mut s = text;
    if s.ends_with('\n') {
        s.pop();
        if s.ends_with('\r') {
            s.pop();
        }
    }
    Ok(Secret::new(s))
}

/// OLD VS NEW: prvd-conn's own test of a `safe://` value (kept here as the
/// old side) against the fleet's grammar. Expected divergence: a reference
/// with a `..` segment is no reference now (fndn_prim refuses a path that
/// climbs out of its backend).
#[cfg(test)]
mod prim_secret_diff {
    fn old_is_ref(v: &str) -> bool {
        let v = v.trim();
        v.len() > "safe://".len() && v.starts_with("safe://") && !v.contains(char::is_whitespace)
    }

    #[test]
    fn the_safe_reference_test_is_the_same() {
        for v in ["safe://bao/kv/ao/connections/ssh/host1#password", " safe://bao/kv/x#f \n", "safe://", "safe:// x", "safe://a b", "file:/etc/x", "vault:c/p#f", "env:X", "plain", "", "SAFE://bao/x", "safe:/bao"] {
            assert_eq!(super::is_ref(v), old_is_ref(v), "{v:?}");
        }
        assert!(old_is_ref("safe://bao/../etc#x") && !super::is_ref("safe://bao/../etc#x"), "the expected divergence: a .. segment");
    }
}
