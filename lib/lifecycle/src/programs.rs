//! AN EXTERNAL PROVIDER'S PROGRAM IS THE ONE THAT WAS ACTIVATED.
//!
//! `aoex prvd activate` records the SHA-256 checksum of every program the
//! provider brings. Before a family uses the provider ([`crate::admit`]) and
//! before `aoex prvd` starts one of its programs, the file is compared with
//! that record. What happens when it differs is the setting
//! `prvd.external.changed` (`AO_PRVD_EXTERNAL_CHANGED`):
//!
//! * `warn` (default): the call goes on and says so on stderr (an update of
//!   the provider's package changes its program too);
//! * `refuse`: the call is refused (PRVD3102E) until someone activates the
//!   provider again, which records the new checksum.
//!
//! A provider activated before checksums were recorded is not compared. A
//! file whose inode, size and change time are as recorded is not read again.

use crate::{Record, Store};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

pub const CHANGED_ENV: &str = "AO_PRVD_EXTERNAL_CHANGED";

/// What a changed program means (`prvd.external.changed`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnChange {
    Warn,
    Refuse,
}

impl OnChange {
    /// From the setting's text; empty = `warn`.
    pub fn parse(value: Option<&str>) -> Result<OnChange, String> {
        match value.map(str::trim).filter(|v| !v.is_empty()) {
            None | Some("warn") => Ok(OnChange::Warn),
            Some("refuse") => Ok(OnChange::Refuse),
            Some(v) => Err(format!("prvd.external.changed ({CHANGED_ENV}) is `{v}` — one of warn · refuse")),
        }
    }
    pub fn from_env() -> Result<OnChange, String> {
        OnChange::parse(std::env::var(CHANGED_ENV).ok().as_deref())
    }
}

/// One program as it was when the provider was activated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Program {
    /// the file the name stood for
    pub file: PathBuf,
    pub sha256: String,
    /// inode, size and change time: the same stamp is the same content
    #[serde(default)]
    pub stamp: String,
}

/// The file of a program: a path as written, a bare name from PATH.
fn file_of(program: &str) -> Option<PathBuf> {
    if program.contains('/') {
        return Some(PathBuf::from(program)).filter(|p| p.is_file());
    }
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(program)).find(|p| p.is_file())
}

fn stamp_of(file: &Path) -> std::io::Result<String> {
    let m = std::fs::metadata(file)?;
    Ok(format!("{}:{}:{}:{}.{:09}", m.dev(), m.ino(), m.size(), m.ctime(), m.ctime_nsec()))
}

fn sha256_of(file: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(file)?;
    let (mut h, mut buf) = (Sha256::new(), vec![0; 1 << 16]);
    loop {
        match f.read(&mut buf)? {
            0 => return Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect()),
            n => h.update(&buf[..n]),
        }
    }
}

/// The programs as they are now. One that is not there is left out: the
/// probe says that it is missing.
pub fn take(programs: &[String]) -> Result<BTreeMap<String, Program>, String> {
    let mut out = BTreeMap::new();
    for p in programs {
        let Some(file) = file_of(p) else { continue };
        let e = |e: std::io::Error| format!("the checksum of {}: {e}", file.display());
        // the stamp first: a file changed in between is read again later
        let stamp = stamp_of(&file).map_err(e)?;
        let sha256 = sha256_of(&file).map_err(e)?;
        out.insert(p.clone(), Program { file, sha256, stamp });
    }
    Ok(out)
}

/// Record the programs of an activated provider; true when they differ
/// from what was recorded.
pub fn record(data: &Path, family: &str, provider: &str, programs: &[String]) -> Result<bool, String> {
    let now = take(programs)?;
    let mut st = Store::load(data)?;
    let r = st.entry(family, provider);
    let sums = |m: &BTreeMap<String, Program>| m.iter().map(|(k, p)| (k.clone(), p.sha256.clone())).collect::<Vec<_>>();
    let differs = sums(&r.programs) != sums(&now);
    if r.programs != now {
        r.programs = now;
        st.save(data)?;
    }
    Ok(differs)
}

/// What changed since the provider was activated, one sentence a program.
pub fn changes(r: &Record) -> Vec<String> {
    let mut out = Vec::new();
    for (name, was) in &r.programs {
        let Some(file) = file_of(name) else {
            out.push(format!("its program {name} is gone"));
            continue;
        };
        if !was.stamp.is_empty() && stamp_of(&file).is_ok_and(|s| s == was.stamp) {
            continue;
        }
        match sha256_of(&file) {
            Ok(s) if s == was.sha256 => {}
            Ok(s) => out.push(format!("its program {} is not the one that was activated (sha256 {}…, was {}…)", file.display(), &s[..12], was.sha256.get(..12).unwrap_or(&was.sha256))),
            Err(e) => out.push(format!("its program {} cannot be read: {e}", file.display())),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Change, Decision, Verb};

    fn activated(d: &Path) -> String {
        let p = d.join("acme");
        std::fs::write(&p, "#!/bin/sh\necho one\n").unwrap();
        let p = p.display().to_string();
        crate::apply(d, Verb::Activate, &Change { family: "wfen", provider: "acme", default: None, names: vec!["acme".into()], reason: "", until: None, by: "bs29", now: 1 }).unwrap();
        assert!(record(d, "wfen", "acme", std::slice::from_ref(&p)).unwrap());
        p
    }
    fn found(d: &Path) -> Vec<String> {
        changes(Store::load(d).unwrap().get("wfen", "acme").unwrap())
    }

    #[test]
    fn a_program_that_was_replaced_is_noticed() {
        let t = tempfile::tempdir().unwrap();
        let p = activated(t.path());
        assert_eq!(found(t.path()), Vec::<String>::new());
        // the same length: the size says nothing
        std::fs::write(&p, "#!/bin/sh\necho two\n").unwrap();
        assert!(found(t.path())[0].contains("is not the one that was activated"), "{:?}", found(t.path()));
        // activated again: the new one is the right one
        assert!(record(t.path(), "wfen", "acme", std::slice::from_ref(&p)).unwrap());
        assert_eq!(found(t.path()), Vec::<String>::new());
        // the same content written again is no change
        std::fs::write(&p, "#!/bin/sh\necho two\n").unwrap();
        assert_eq!(found(t.path()), Vec::<String>::new());
        std::fs::remove_file(&p).unwrap();
        assert!(found(t.path())[0].contains("is gone"));
    }

    #[test]
    fn a_changed_program_is_refused_when_the_setting_says_so() {
        let t = tempfile::tempdir().unwrap();
        let p = activated(t.path());
        let ask = |on| crate::admit_with(t.path(), "wfen", "acme", 2, on).unwrap();
        assert_eq!(ask(OnChange::Refuse), Ok(()));
        std::fs::write(&p, "#!/bin/sh\necho two\n").unwrap();
        assert_eq!(ask(OnChange::Warn), Ok(()));
        let r = ask(OnChange::Refuse).unwrap_err();
        assert_eq!((r.id(), r.state.as_str()), ("PRVD3102E", "changed"));
        assert!(r.to_string().contains("not the one that was activated"), "{r}");
        // nothing recorded, nothing compared
        assert_eq!(crate::admit_with(t.path(), "wfen", "other", 2, OnChange::Refuse).unwrap(), Ok(()));
    }

    #[test]
    fn an_old_record_is_read_and_a_wrong_setting_is_said() {
        let r: Record = serde_json::from_str(r#"{"family":"wfen","provider":"acme","decision":"active"}"#).unwrap();
        assert_eq!((r.decision, changes(&r).len()), (Some(Decision::Active), 0));
        assert_eq!(OnChange::parse(Some("")).unwrap(), OnChange::Warn);
        assert!(OnChange::parse(Some("stop")).unwrap_err().contains("warn · refuse"));
    }
}
