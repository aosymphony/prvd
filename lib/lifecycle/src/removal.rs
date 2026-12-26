//! THE STATE `uninstalled` (provider-concept §2.1c, D16): a provider's
//! internal components were removed from this installation (`aoex prvd
//! uninstall`). The record of each family that used it says when and by
//! whom; the decision and the last probe are dropped — a provider installed
//! again starts as every newly installed one (an external drop-in inactive
//! until someone activates it). The transition is one line of the audit
//! trail, as every lifecycle transition.

use super::*;

/// What one uninstall needs to know.
pub struct Removal<'a> {
    pub family: &'a str,
    pub provider: &'a str,
    /// the state it had at this installation (`active`, `configured` …)
    pub from: &'a str,
    /// what was removed and what was kept, for the audit trail
    pub detail: &'a str,
    pub by: &'a str,
    pub now: i64,
}

/// RECORD AN UNINSTALL: the record marked `uninstalled`, one audit line
/// written (verb `uninstall`, `<from>` → `uninstalled`).
pub fn uninstalled(data: &Path, r: &Removal) -> Result<AuditLine, String> {
    let mut st = Store::load(data)?;
    let rec = st.entry(r.family, r.provider);
    rec.decision = None;
    rec.reason = String::new();
    rec.until = None;
    rec.probe = None;
    rec.by = r.by.to_string();
    rec.at = r.now;
    rec.uninstalled = Some(r.now);
    st.save(data)?;
    let line = AuditLine { at: r.now, by: r.by.into(), family: r.family.into(), provider: r.provider.into(), verb: "uninstall".into(), from: r.from.into(), to: Effective::Uninstalled.as_str().into(), reason: r.detail.into(), until: None };
    audit(data, &line)?;
    if let Some(warn) = notify::send(&line) {
        eprintln!("{warn}");
    }
    Ok(line)
}

/// The (family, provider) records marked uninstalled — what `status` shows
/// of providers whose part is no longer in the installation.
pub fn uninstalled_records(st: &Store) -> Vec<&Record> {
    st.records.values().filter(|r| r.uninstalled.is_some()).collect()
}

/// THE FAMILIES THAT USE A PROVIDER by their own decision: every family
/// with a record that says active or suspended (a suspension is temporary:
/// the family still counts on it).
pub fn deciding_families(st: &Store, provider: &str, now: i64) -> Vec<String> {
    st.records
        .values()
        .filter(|r| r.provider == provider && matches!(r.decision_now(now), Some(Decision::Active | Decision::Suspended)))
        .map(|r| r.family.clone())
        .collect()
}

/// The families that said no: a record that says deactivated.
pub fn refusing_families(st: &Store, provider: &str, now: i64) -> Vec<String> {
    st.records.values().filter(|r| r.provider == provider && r.decision_now(now) == Some(Decision::Deactivated)).map(|r| r.family.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change<'a>(family: &'a str, provider: &'a str, now: i64) -> Change<'a> {
        Change { family, provider, default: None, names: vec![provider.to_string()], reason: "", until: None, by: "op", now }
    }

    // tests: uninstall, status, audit
    #[test]
    fn an_uninstall_is_recorded_audited_and_read_as_uninstalled() {
        let d = tempfile::tempdir().unwrap();
        apply(d.path(), Verb::Activate, &change("wfen", "acme", 100)).unwrap();
        let st = Store::load(d.path()).unwrap();
        assert_eq!(deciding_families(&st, "acme", 100), vec!["wfen".to_string()]);
        let line = uninstalled(d.path(), &Removal { family: "wfen", provider: "acme", from: "active", detail: "drop-in removed; connections kept", by: "admin", now: 200 }).unwrap();
        assert_eq!((line.verb.as_str(), line.from.as_str(), line.to.as_str()), ("uninstall", "active", "uninstalled"));
        let st = Store::load(d.path()).unwrap();
        let rec = st.get("wfen", "acme").unwrap();
        assert_eq!((rec.decision, rec.uninstalled, rec.by.as_str()), (None, Some(200), "admin"));
        assert!(deciding_families(&st, "acme", 300).is_empty());
        // not installed + the mark = uninstalled; no mark, no decision = available
        assert_eq!(effective(Some(rec), false, false, None, 300), Effective::Uninstalled);
        assert_eq!(effective(None, false, false, None, 300), Effective::Available);
        assert_eq!(uninstalled_records(&st).len(), 1);
        let trail = read_audit(d.path(), Some("acme"), None);
        assert_eq!(trail.last().map(|l| l.verb.as_str()), Some("uninstall"));
        assert_eq!(trail.last().map(|l| l.reason.as_str()), Some("drop-in removed; connections kept"));
    }

    // tests: uninstall, activate
    #[test]
    fn a_provider_installed_again_starts_without_the_old_decision() {
        let d = tempfile::tempdir().unwrap();
        apply(d.path(), Verb::Activate, &change("wfen", "acme", 100)).unwrap();
        uninstalled(d.path(), &Removal { family: "wfen", provider: "acme", from: "active", detail: "", by: "admin", now: 200 }).unwrap();
        let st = Store::load(d.path()).unwrap();
        // the part is back: no decision is left, so an external drop-in is inactive
        assert_eq!(effective(st.get("wfen", "acme"), true, true, None, 300), Effective::Configured);
        // activating it clears the mark
        apply(d.path(), Verb::Activate, &change("wfen", "acme", 400)).unwrap();
        let st = Store::load(d.path()).unwrap();
        assert_eq!(st.get("wfen", "acme").unwrap().uninstalled, None);
        assert!(uninstalled_records(&st).is_empty());
    }

    // tests: uninstall
    #[test]
    fn the_families_that_refuse_a_provider_are_not_its_users() {
        let d = tempfile::tempdir().unwrap();
        apply(d.path(), Verb::Activate, &change("wfen", "acme", 100)).unwrap();
        apply(d.path(), Verb::Deactivate, &change("wfen", "acme", 110)).unwrap();
        apply(d.path(), Verb::Activate, &change("snap", "acme", 120)).unwrap();
        let st = Store::load(d.path()).unwrap();
        assert_eq!(deciding_families(&st, "acme", 200), vec!["snap".to_string()]);
        assert_eq!(refusing_families(&st, "acme", 200), vec!["wfen".to_string()]);
    }
}
