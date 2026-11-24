use super::*;

fn ch<'a>(reason: &'a str, until: Option<i64>, now: i64) -> Change<'a> {
    Change { family: "prot", provider: "vmware-vsphere", default: Some(Decision::Active), names: vec!["vmware".into()], reason, until, by: "bs29", now }
}

#[test]
fn no_file_admits_everything() {
    let t = tempfile::tempdir().unwrap();
    assert_eq!(admit_in(t.path(), "prot", "vmware", 100), Ok(()));
}

#[test]
fn a_suspension_refuses_by_any_selecting_word_in_its_family_only() {
    let t = tempfile::tempdir().unwrap();
    apply(t.path(), Verb::Suspend, &ch("vCenter upgrade", Some(500), 100)).unwrap();
    let r = admit_in(t.path(), "prot", "vmware", 200).unwrap_err();
    assert_eq!((r.provider.as_str(), r.state.as_str(), r.reason.as_str()), ("vmware-vsphere", "suspended", "vCenter upgrade"));
    assert!(r.to_string().contains("until 1970-01-01T00:08:20Z"), "{r}");
    assert_eq!(r.id(), "PRVD3100E");
    assert!(admit_in(t.path(), "prot", "vmware-vsphere", 200).is_err(), "the provider id selects it too");
    assert_eq!(admit_in(t.path(), "snap", "vmware", 200), Ok(()), "another family's use is its own");
    assert_eq!(admit_in(t.path(), "prot", "vmware", 600), Ok(()), "a suspension ends by itself at --until");
}

// tests: suspend, resume, deactivate, audit
#[test]
fn the_transitions_and_their_refusals() {
    let t = tempfile::tempdir().unwrap();
    assert!(apply(t.path(), Verb::Suspend, &ch("", None, 1)).unwrap_err().contains("reason"));
    assert!(apply(t.path(), Verb::Resume, &ch("", None, 1)).unwrap_err().contains("not suspended"));
    assert!(apply(t.path(), Verb::Activate, &ch("", None, 1)).unwrap_err().contains("already active"));
    apply(t.path(), Verb::Suspend, &ch("maintenance", None, 2)).unwrap();
    assert!(apply(t.path(), Verb::Activate, &ch("", None, 3)).unwrap_err().contains("resume it"));
    apply(t.path(), Verb::Resume, &ch("", None, 4)).unwrap();
    apply(t.path(), Verb::Deactivate, &ch("retired", None, 5)).unwrap();
    let r = admit_in(t.path(), "prot", "vmware", 6).unwrap_err();
    assert_eq!((r.state.as_str(), r.id()), ("deactivated", "PRVD3101E"));
    assert!(apply(t.path(), Verb::Suspend, &ch("x", None, 7)).unwrap_err().contains("not active"));
    let a = read_audit(t.path(), Some("vmware-vsphere"), None);
    assert_eq!(a.iter().map(|l| format!("{}:{}>{}", l.verb, l.from, l.to)).collect::<Vec<_>>(), ["suspend:active>suspended", "resume:suspended>active", "deactivate:active>deactivated"]);
}

#[test]
fn an_external_provider_starts_inactive() {
    let t = tempfile::tempdir().unwrap();
    let c = Change { default: None, ..ch("", None, 1) };
    assert!(apply(t.path(), Verb::Deactivate, &c).unwrap_err().contains("not active"));
    let l = apply(t.path(), Verb::Activate, &c).unwrap();
    assert_eq!((l.from.as_str(), l.to.as_str()), ("inactive", "active"));
}

#[test]
fn the_derived_state() {
    let mut r = Record::new("prot", "clamav");
    assert_eq!(effective(None, false, true, Some(Decision::Active), 0), Effective::Available);
    assert_eq!(effective(None, true, true, Some(Decision::Active), 0), Effective::Active);
    assert_eq!(effective(None, true, false, None, 0), Effective::Installed);
    assert_eq!(effective(None, true, true, None, 0), Effective::Configured);
    r.probe = Some(Probe { at: 1, ok: true, findings: vec![] });
    assert_eq!(effective(Some(&r), true, true, None, 0), Effective::Ready);
    r.probe = Some(Probe { at: 1, ok: false, findings: vec!["clamscan not on PATH".into()] });
    assert_eq!(effective(Some(&r), true, true, Some(Decision::Active), 0), Effective::Degraded);
    r.decision = Some(Decision::Suspended);
    assert_eq!(effective(Some(&r), true, true, Some(Decision::Active), 0), Effective::Suspended);
    assert_eq!(effective(Some(&r), false, true, Some(Decision::Active), 0), Effective::Uninstalled);
}

#[test]
fn a_probe_that_turns_is_audited_once() {
    let t = tempfile::tempdir().unwrap();
    for ok in [true, true, false] {
        record_probe(t.path(), "prot", "clamav", vec!["clamav".into()], Probe { at: 1, ok, findings: vec![] }, "bs29").unwrap();
    }
    let a = read_audit(t.path(), None, Some("prot"));
    assert_eq!(a.iter().map(|l| l.to.as_str()).collect::<Vec<_>>(), ["ready", "probe failed"]);
}

/// every PRVD id the crates emit is in the family's message catalogue
#[test]
fn every_emitted_message_id_is_catalogued() {
    let cat: serde_yaml::Value = serde_yaml::from_str(include_str!("../../../specs/msgs/messages.yaml")).unwrap();
    let msgs = cat["messages"].as_mapping().unwrap();
    let has = |id: &str| {
        let n: u64 = id[4..8].parse().unwrap();
        // `0002:` is read as the string "0002", `3100:` as a number
        msgs.get(serde_yaml::Value::from(n))
            .or_else(|| msgs.get(serde_yaml::Value::from(&id[4..8])))
            .is_some_and(|m| m["severity"].as_str() == Some(&id[8..9]))
    };
    for src in [include_str!("lib.rs"), include_str!("../../protocol/src/server.rs")] {
        for (i, _) in src.match_indices("\"PRVD") {
            let id = &src[i + 1..i + 10];
            assert!(has(id), "{id} is emitted but not in specs/msgs/messages.yaml");
        }
    }
}
