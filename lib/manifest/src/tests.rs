use super::*;
use std::path::Path;

const SAP: &str = r#"
provider: sap
title: SAP S/4HANA
vendor: SAP SE
what: BC-XBP over RFC
class: erp
version: 1.0.0
state: partial
licence: Proprietary
connections: [sap]
requires: {protocol: [1], points: {wfen.runner: 1}}
certification:
  - {by: SAP ICC, version: 1.0.0, status: planned}
contributes:
  - point: wfen.runner
    name: sap
    load: external
    exec: {program: aoex-sapi, args: [prvd]}
    operations: [sap-xbp-job]
    params: [sap-destination]
    edition: enterprise
  - point: sapi.cli
    name: aoex-sapi
    load: builtin
    crate: aoex-sapi
install: {scope: shared}
"#;

fn errors(f: &[Finding]) -> Vec<String> {
    f.iter().filter(|f| f.level == Level::Error).map(|f| f.message.clone()).collect()
}

#[test]
fn a_good_part_parses_and_validates() {
    let (p, f) = Part::load(SAP, "sap.yaml", Some("sap"));
    assert!(errors(&f).is_empty(), "{f:?}");
    let p = p.unwrap();
    assert_eq!(p.contributes.len(), 2);
    assert_eq!(p.contributes[0].load, Load::External);
    assert_eq!(p.contributes[1].krate.as_deref(), Some("aoex-sapi"));
    assert_eq!(p.install.scope, Some(Scope::Shared));
    assert!(p.install.shareable());
}

#[test]
fn the_file_name_is_the_provider_id() {
    let (_, f) = Part::load(SAP, "x.yaml", Some("veeam"));
    assert!(errors(&f).iter().any(|m| m.contains("named `veeam.yaml`")), "{f:?}");
}

#[test]
fn unknown_and_missing_keys_are_named() {
    let t = "provider: x\nclass: other\nversion: 1.0.0\nstate: live\nlicence: MIT\ncontributes:\n  - {point: a.b, name: n, load: builtin, crate: c, colour: red}\nflavour: 1\n";
    let (_, f) = Part::load(t, "x.yaml", None);
    let e = errors(&f);
    assert!(e.iter().any(|m| m.contains("unknown key `flavour`")), "{e:?}");
    assert!(e.iter().any(|m| m.contains("contributes[0]: unknown key `colour`")), "{e:?}");
    let (_, f) = Part::load("provider: x\ncontributes: []\n", "x.yaml", None);
    let e = errors(&f);
    for k in ["version", "state", "licence", "class"] {
        assert!(e.iter().any(|m| m.contains(&format!("`{k}` is required"))), "{k}: {e:?}");
    }
}

#[test]
fn a_bad_enum_value_is_a_finding_not_a_panic() {
    let t = SAP.replace("state: partial", "state: shiny");
    let (p, f) = Part::load(&t, "sap.yaml", None);
    assert!(p.is_none());
    assert!(errors(&f).iter().any(|m| m.contains("shiny")), "{f:?}");
}

#[test]
fn a_part_states_its_licence_as_an_spdx_id_or_proprietary() {
    for l in ["MIT", "MPL-2.0", "Apache-2.0", "AGPL-3.0-only", "Proprietary"] {
        let t = SAP.replace("licence: Proprietary", &format!("licence: {l}"));
        let (p, f) = Part::load(&t, "sap.yaml", None);
        assert!(errors(&f).is_empty(), "{l}: {f:?}");
        let p = p.unwrap();
        assert_eq!(p.licence.as_str(), l);
        assert_eq!(p.licence.is_open(), l != "Proprietary");
        assert!(Licence::ALL.contains(&p.licence));
    }
    assert_eq!(Licence::ALL.len(), 5);
    // not a licence of the list: refused, and the message names it and what is allowed
    for bad in ["GPL-2.0-only", "mpl-2.0", "Apache 2.0"] {
        let t = SAP.replace("licence: Proprietary", &format!("licence: {bad}"));
        let (p, f) = Part::load(&t, "sap.yaml", None);
        assert!(p.is_none(), "{bad}");
        let e = errors(&f);
        assert!(e.iter().any(|m| m.contains(bad) && m.contains("MPL-2.0") && m.contains("Proprietary")), "{bad}: {e:?}");
    }
}

// tests: check
#[test]
fn the_limits_of_an_external_contribution() {
    let p = Part::parse(SAP, "t").unwrap();
    let ext = p.contributes.iter().position(|c| c.load == Load::External).expect("SAP has an external contribution");
    let builtin = p.contributes.iter().position(|c| c.load == Load::Builtin).expect("SAP has a builtin contribution");
    let mut ok = p.clone();
    ok.contributes[ext].limits = Some(prvd_protocol::Limits { cpu_percent: Some(50), memory: Some("512MiB".into()), tasks: Some(64), network: true });
    assert!(errors(&ok.validate("t", None)).is_empty(), "{:?}", errors(&ok.validate("t", None)));
    let mut bad = p.clone();
    bad.contributes[ext].limits = Some(prvd_protocol::Limits { memory: Some("lots".into()), ..Default::default() });
    bad.contributes[builtin].limits = Some(prvd_protocol::Limits::default());
    let e = errors(&bad.validate("t", None));
    assert!(e.iter().any(|m| m.contains("limits.memory `lots`")), "{e:?}");
    assert!(e.iter().any(|m| m.contains("limits are for an external contribution")), "{e:?}");
    // in YAML, a key of the limits that does not exist is refused
    let text = SAP.replacen("load: external", "load: external\n    limits: {cpu: 50}", 1);
    assert!(Part::load(&text, "sap.yaml", None).0.is_none() || !errors(&Part::load(&text, "sap.yaml", None).1).is_empty());
}

#[test]
fn the_rules_of_one_part() {
    let mut p = Part::parse(SAP, "t").unwrap();
    p.provider = "SAP_ERP".into();
    p.version = "v1.0".into();
    p.contributes[0].exec = None;
    p.contributes[1].krate = None;
    p.contributes.push(p.contributes[1].clone());
    p.install.shareable = Some(false);
    p.certification[0].status = "maybe".into();
    p.requires.protocol.clear();
    let e = errors(&p.validate("t", None));
    for want in [
        "not a lowercase kebab id",
        "not a semantic version",
        "needs `exec:",
        "needs `crate:`",
        "declared twice",
        "shareable: false",
        "status `maybe`",
        "requires.protocol",
    ] {
        assert!(e.iter().any(|m| m.contains(want)), "{want}: {e:?}");
    }
}

#[test]
fn points_and_semver() {
    let r = PointRef::parse("wfen.runner@1").unwrap();
    assert_eq!((r.family.as_str(), r.point.as_str(), r.contract), ("wfen", "runner", Some(1)));
    assert_eq!(r.id(), "wfen.runner");
    assert_eq!(r.to_string(), "wfen.runner@1");
    assert!(PointRef::parse("wfen.foreign-product").is_ok());
    for bad in ["wfen", "wfen.runner@0", "wfen.runner@x", "Wfen.runner", "wfen..x"] {
        assert!(PointRef::parse(bad).is_err(), "{bad}");
    }
    for good in ["1.0.0", "0.10.2", "1.0.0-rc.1", "1.0.0+b5", "2.0.0-a+b"] {
        assert!(is_semver(good), "{good}");
    }
    for bad in ["1.0", "v1.0.0", "01.0.0", "1.0.0-", "1.0.0+", "1.x.0"] {
        assert!(!is_semver(bad), "{bad}");
    }
    assert!(is_kebab("netapp-ontap") && !is_kebab("netapp_ontap") && !is_kebab("-x") && !is_kebab("x-"));
}

fn write(p: &Path, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

const WFEN_POINTS: &str = "family: wfen\npoints:\n  - {id: wfen.runner, contract: 1, what: runs one step, external: false}\n";

// tests: show
#[test]
fn the_fleet_is_joined_by_provider_id() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    write(&r.join("wfen/specs/extension-points.yaml"), WFEN_POINTS);
    write(&r.join("wfen/Cargo.toml"), "");
    write(
        &r.join("wfen/specs/providers/slurm.yaml"),
        "provider: slurm\ntitle: Slurm\nvendor: SchedMD\nwhat: HPC\nclass: workload\nsubclass: hpc-batch\nversion: 1.0.0\nstate: live\nlicence: MIT\ncontributes:\n  - {point: wfen.runner, name: slurm, load: builtin, crate: wfen-lib-runner-slurm}\n",
    );
    write(&r.join("sapi/Cargo.toml"), "");
    write(&r.join("sapi/specs/providers/sap.yaml"), SAP);
    let cat = fleet(r);
    assert_eq!(cat.parts.len(), 2);
    let provs = cat.providers();
    assert_eq!(provs["slurm"].scope(), Scope::Local);
    assert_eq!(provs["sap"].scope(), Scope::Shared);
    assert_eq!(provs["sap"].hosts().into_iter().collect::<Vec<_>>(), vec!["sapi", "wfen"]);
    let types: std::collections::BTreeSet<String> = ["sap".to_string()].into();
    let f = cat.check(Some(&types));
    assert!(errors(&f).is_empty(), "{f:?}");
    // the external contribution on a host without an adapter is a warning
    assert!(f.iter().any(|x| x.level == Level::Warning && x.message.contains("no external adapter")), "{f:?}");
    // sapi hosts no points file here: not checked, said so
    assert!(f.iter().any(|x| x.message.contains("family sapi declares no extension points")), "{f:?}");
    let v = cat.to_value(Some(r));
    assert_eq!(v["providers"]["sap"]["parts"][0]["file"], "sapi/specs/providers/sap.yaml");
    assert_eq!(v["points"]["wfen"]["points"][0]["id"], "wfen.runner");
}

#[test]
fn the_joined_rules() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    write(&r.join("wfen/specs/extension-points.yaml"), WFEN_POINTS);
    // an unknown point of a hosting family, a contract mismatch, a claim twice
    write(
        &r.join("wfen/specs/providers/a.yaml"),
        "provider: a\nversion: 1.0.0\nstate: live\nlicence: MIT\nconnections: [nope]\ncontributes:\n  - {point: wfen.runer, name: a, load: builtin, crate: c}\n  - {point: wfen.runner@2, name: x, load: builtin, crate: c}\n",
    );
    write(
        &r.join("snap/specs/providers/b.yaml"),
        "provider: b\ntitle: B\nvendor: V\nwhat: w\nclass: workload\nsubclass: hosts\nversion: 1.0.0\nstate: live\nlicence: MIT\ncertification: [{by: X, version: 1.0.0, status: certified}]\ncontributes:\n  - {point: wfen.runner, name: x, load: builtin, crate: c}\n",
    );
    write(
        &r.join("wfen/specs/providers/b.yaml"),
        "provider: b\nclass: database\nsubclass: relational\nversion: 1.1.0\nstate: live\nlicence: MIT\ncontributes:\n  - {point: wfen.runner, name: y, load: builtin, crate: c}\n",
    );
    // a family named like a prvd verb
    std::fs::create_dir_all(r.join("list/specs")).unwrap();
    let cat = fleet(r);
    let e = errors(&cat.check(Some(&Default::default())));
    for want in [
        "no part carries title",
        "connection type `nope` is not defined",
        "wfen.runer is not an extension point of wfen",
        "needs contract 2",
        "claimed by providers",
        "share one version",
        "equals a prvd verb",
        "`class` is required",
        "different classes (database, workload)",
    ] {
        assert!(e.iter().any(|m| m.contains(want)), "{want}: {e:?}");
    }
}

#[test]
fn an_installation_reads_shipped_parts_and_drop_ins() {
    let d = tempfile::tempdir().unwrap();
    let h = d.path();
    write(&h.join("wfen/specs/extension-points.yaml"), WFEN_POINTS);
    write(
        &h.join("wfen/specs/providers/slurm.yaml"),
        "provider: slurm\ntitle: Slurm\nvendor: SchedMD\nwhat: HPC\nclass: workload\nsubclass: hpc-batch\nversion: 1.0.0\nstate: live\nlicence: MIT\ncontributes:\n  - {point: wfen.runner, name: slurm, load: builtin, crate: c}\n",
    );
    write(
        &h.join("wfen/providers/acme/provider.yaml"),
        "provider: acme\ntitle: Acme\nvendor: Acme\nwhat: a scheduler\nclass: workflow\nversion: 0.1.0\nstate: live\nlicence: Proprietary\nrequires: {protocol: [1]}\ncontributes:\n  - {point: wfen.runner, name: acme, load: external, exec: {program: bin/acme}}\n",
    );
    write(&h.join("prvd/providers/sap/provider.yaml"), SAP);
    std::fs::create_dir_all(h.join("config")).unwrap();
    let cat = installed(h);
    let p = cat.providers();
    assert_eq!(p["acme"].parts[0].source, Source::Local);
    assert_eq!(p["sap"].parts[0].source, Source::Shared);
    assert_eq!(p["slurm"].parts[0].source, Source::Family);
    assert!(!cat.families.contains("config"));
}

#[test]
fn the_class_list_is_the_shipped_file() {
    let c = classes();
    assert!(c.len() >= 10, "{c:?}");
    assert_eq!(c[0].key, "workflow", "the display order starts with workflow");
    assert_eq!(c.last().unwrap().key, "other", "other is last");
    for k in ["workflow", "workload", "database", "identity", "ai", "erp", "facility"] {
        assert!(class(k).is_some(), "{k}");
    }
    assert!(parse_classes("classes:\n  - {key: a, title: A, icon: x, what: w}\n  - {key: a, title: A, icon: x, what: w}\n").unwrap_err().contains("twice"));
    assert!(parse_classes("classes:\n  - {key: A_b, title: A, icon: x, what: w}\n").is_err());
    assert!(parse_classes("classes:\n  - {key: a, title: '', icon: x, what: w}\n").is_err());
    assert!(parse_classes("classes: []\n").is_err());
}

#[test]
fn a_fabric_family_maps_to_one_class() {
    // the shipped mapping: a fabric id, a family, a moni watch identity
    for (fabric, want) in [
        ("db-pg", "database"), ("fs-lnx-ext4", "filesystem"), ("filesystem-deep-scan", "filesystem"),
        ("net-arista", "network"), ("stor#fas1", "storage"), ("net#sw1", "network"), ("virt-vsphere", "virtualization"),
        ("ctr-podman", "container"), ("objstor-minio", "storage"), ("host", "workload"), ("saas-jira", "saas"), ("app-m365", "saas"), ("cloud-aws", "cloud"),
        // out of band: a server's BMC, the building's controllers
        ("bmc-redfish", "facility"), ("bmc#ao01-bmc", "facility"), ("facility-bacnet", "facility"), ("facility-modbus", "facility"),
    ] {
        assert_eq!(class_of_fabric(fabric).map(|c| c.key.as_str()), Some(want), "{fabric}");
    }
    assert!(class_of_fabric("nope-x").is_none());
    for k in ["filesystem", "network"] {
        assert!(class(k).is_some_and(|c| !c.fabrics.is_empty()), "{k}");
    }
    // a family in two classes, twice in one, or not a family: refused
    let two = "classes:\n  - {key: a, title: A, icon: x, fabrics: [db], what: w}\n  - {key: b, title: B, icon: y, fabrics: [fs, db], what: w}\n";
    assert!(parse_classes(two).unwrap_err().contains("fabric `db` is in two places, `a` and `b`"));
    assert!(parse_classes("classes:\n  - {key: a, title: A, icon: x, fabrics: [db, db], what: w}\n").unwrap_err().contains("listed twice"));
    assert!(parse_classes("classes:\n  - {key: a, title: A, icon: x, fabrics: [db-pg], what: w}\n").unwrap_err().contains("not a fabric family"));
    // no fabrics: none (a class no disc fabric discovers)
    assert!(parse_classes("classes:\n  - {key: a, title: A, icon: x, what: w}\n").unwrap()[0].fabrics.is_empty());
    // object storage is no class of its own: storage › object
    assert!(class("object-storage").is_none());
    assert!(class("security").is_some_and(|c| c.subclass("malware-scan").is_some()));
}

#[test]
fn a_multiprotocol_fabric_names_the_subclasses_it_may_serve() {
    let of = |f: &str| protocols_of_fabric(f).iter().map(|s| s.key.as_str()).collect::<Vec<_>>();
    assert_eq!(of("stor-ontap"), ["nas", "block", "object"], "its default first");
    assert_eq!(of("stor-sys-netapp-ontap#fas1"), ["nas", "block", "object"]);
    assert_eq!(of("stor-pure-fa"), ["block", "nas"]);
    assert_eq!(of("stor-huawei-dorado"), ["block", "nas", "object"]);
    assert_eq!(of("objstor-ceph#fsid"), ["object", "block", "nas"]);
    assert_eq!(of("objstor-ceph-mon"), ["object", "block", "nas"], "an id continuing the entry");
    assert!(of("stor-hnas").is_empty(), "one place");
    assert!(of("db-pg").is_empty());
    // every multiprotocol fabric's default place is its first protocol
    for c in classes() {
        for m in &c.multiprotocol {
            for f in &m.fabrics {
                assert_eq!(subclass_of_fabric(f).map(|s| s.key.as_str()), Some(m.protocols[0].as_str()), "{f}");
            }
        }
    }
    let list = |extra: &str| parse_classes(&format!("classes:\n- key: storage\n  title: S\n  icon: s\n  fabrics: [stor]\n  what: w\n  subclasses:\n  - {{key: block, title: B, fabrics: [stor-a], what: w}}\n  - {{key: nas, title: N, fabrics: [], what: w}}\n  multiprotocol:\n  - {extra}\n"));
    assert!(list("{fabrics: [stor-a], protocols: [block, nas]}").is_ok());
    assert!(list("{fabrics: [stor-a], protocols: [block, tape]}").unwrap_err().contains("not one of its subclasses"));
    assert!(list("{fabrics: [stor-a], protocols: [block]}").unwrap_err().contains("two or more"));
    assert!(list("{fabrics: [stor-b], protocols: [block, nas]}").unwrap_err().contains("its default must be one of its protocols"), "stor-b is unspecified");
    assert!(list("{fabrics: [db-x], protocols: [block, nas]}").unwrap_err().contains("matches no fabric entry"));
}

#[test]
fn the_longest_fabric_entry_decides_class_and_subclass() {
    let place = |f: &str| {
        (
            class_of_fabric(f).map(|c| c.key.as_str()),
            subclass_of_fabric(f).map(|s| s.key.as_str()),
        )
    };
    // a subclass's id beats its class's family
    assert_eq!(place("db-pg"), (Some("database"), Some("relational")));
    assert_eq!(place("db-pg-aurora"), (Some("database"), Some("relational")), "an id that continues the entry after a -");
    assert_eq!(place("db-mongodb-sharded"), (Some("database"), Some("document")));
    assert_eq!(place("cache-redis"), (Some("database"), Some("key-value")), "a whole family on a subclass");
    assert_eq!(place("objstor-ceph-rgw"), (Some("storage"), Some("object")));
    assert_eq!(place("net-f5-lb"), (Some("network"), Some("load-balancers")));
    assert_eq!(place("net-sonicwall-fw"), (Some("network"), Some("firewalls")), "not net-sonic: an entry ends at a -");
    assert_eq!(place("net-sonic-switch"), (Some("network"), Some("switching")));
    // another class's longer entry beats the family's class
    assert_eq!(place("stor-sys-hpe-clusterstor"), (Some("filesystem"), Some("distributed")));
    assert_eq!(place("fs-lnx-clt-ceph-rados"), (Some("storage"), Some("object")), "the object side of Ceph");
    // only the class's family: its default subclass, else unspecified
    assert_eq!(place("virt-xen"), (Some("virtualization"), Some("hypervisors")));
    // disc's storage vendors: `aoex disc stor ontap` is a NAS, `… pure-fa` a block array
    assert_eq!(place("stor-ontap"), (Some("storage"), Some("nas")));
    assert_eq!(place("stor-pure-fa"), (Some("storage"), Some("block")));
    for (id, sub) in [("stor-pure-fb", "nas"), ("stor-hnas", "nas"), ("stor-fujitsu-eternus", "block"), ("stor-huawei-dorado", "block"), ("stor-storagegrid", "object"), ("stor-huawei-pacific", "object"), ("stor-centera", "object"), ("stor-spectrum-archive", "tape")] {
        assert_eq!(place(id), (Some("storage"), Some(sub)), "{id}");
    }
    assert_eq!(place("stor-spectrum-protect"), (Some("backup"), Some("software")), "a backup product among disc's stor vendors");
    assert_eq!(place("stor#fas1"), (Some("storage"), None));
    assert_eq!(place("db"), (Some("database"), None));
    assert_eq!(place("nope-x"), (None, None));
    // in a list of one's own: a longer entry wins whichever comes first
    let list = parse_classes(
        "classes:\n  - {key: a, title: A, icon: x, fabrics: [st], what: w, default_subclass: p, subclasses: [{key: p, title: P, what: w}, {key: q, title: Q, fabrics: [st-q], what: w}]}\n  - {key: b, title: B, icon: y, fabrics: [], what: w, subclasses: [{key: r, title: R, fabrics: [st-q-r], what: w}]}\n",
    )
    .unwrap();
    let at = |f: &str| place_of_fabric_in(&list, f).map(|(c, s)| (c.key.clone(), s.map(|s| s.key.clone())));
    assert_eq!(at("st-x"), Some(("a".into(), Some("p".into()))), "the default subclass");
    assert_eq!(at("st-q-1"), Some(("a".into(), Some("q".into()))));
    assert_eq!(at("st-q-r-1"), Some(("b".into(), Some("r".into()))));
    assert_eq!(at("stq"), None, "a prefix that does not end at a - is no match");
}

#[test]
fn a_subclass_list_is_refused_when_malformed() {
    let one = |subs: &str, extra: &str| parse_classes(&format!("classes:\n  - {{key: a, title: A, icon: x, fabrics: [st], what: w{extra}, subclasses: [{subs}]}}\n"));
    assert!(one("{key: p, title: P, what: w}, {key: p, title: P, what: w}", "").unwrap_err().contains("subclass `p` is listed twice"));
    assert!(one("{key: P_q, title: P, what: w}", "").unwrap_err().contains("not a lowercase kebab id"));
    assert!(one("{key: p, title: '', what: w}", "").unwrap_err().contains("needs a title and a what"));
    assert!(one("{key: p, title: P, fabrics: [st], what: w}", "").unwrap_err().contains("fabric `st` is in two places, `a` and `a › p`"));
    assert!(one("{key: p, title: P, what: w}", ", default_subclass: z").unwrap_err().contains("default_subclass `z` is not one of its subclasses"));
    assert!(parse_classes("classes:\n  - {key: a, title: A, icon: x, what: w, default_subclass: p}\n").unwrap_err().contains("has no subclasses"));
    // the shipped file: every class with subclasses names them once; a class of 4 or fewer products has none
    for c in classes() {
        for s in &c.subclasses {
            assert!(c.subclass(&s.key).is_some());
        }
    }
    assert!(class("erp").is_some_and(|c| c.subclasses.is_empty()));
    // all kinds of containers: seven subclasses, the runtimes and the orchestrators placed by their fabrics
    assert_eq!(class("container").map(|c| c.subclass_keys()).as_deref(), Some("oci · orchestrator · system · hpc · sandboxed · wasm · non-linux"));
    for (fabric, want) in [("ctr-podman", Some("oci")), ("ctr-docker", Some("oci")), ("orc-kubernetes", Some("orchestrator")), ("orc", Some("orchestrator")), ("ctr", None)] {
        assert_eq!(class_of_fabric(fabric).map(|c| c.key.as_str()), Some("container"), "{fabric}");
        assert_eq!(subclass_of_fabric(fabric).map(|s| s.key.as_str()), want, "{fabric}");
    }
}

#[test]
fn a_part_names_a_known_subclass_of_its_class() {
    let db = SAP.replace("class: erp", "class: database");
    // missing on a class with subclasses
    let (_, f) = Part::load(&db, "sap.yaml", None);
    assert!(errors(&f).iter().any(|m| m.contains("`subclass` is required — class `database` has subclasses: relational")), "{f:?}");
    // unknown
    let (_, f) = Part::load(&db.replace("class: database", "class: database\nsubclass: object"), "sap.yaml", None);
    assert!(errors(&f).iter().any(|m| m.contains("subclass `object` is not a subclass of `database`")), "{f:?}");
    // on a class without subclasses
    let (_, f) = Part::load(&SAP.replace("class: erp", "class: erp\nsubclass: relational"), "sap.yaml", None);
    assert!(errors(&f).iter().any(|m| m.contains("subclass `relational`: class `erp` has no subclasses")), "{f:?}");
    // known
    let (p, f) = Part::load(&db.replace("class: database", "class: database\nsubclass: relational"), "sap.yaml", None);
    assert!(errors(&f).is_empty(), "{f:?}");
    assert_eq!(p.unwrap().subclass.as_deref(), Some("relational"));
}

#[test]
fn a_part_names_a_known_class_and_its_others_once() {
    let (_, f) = Part::load(&SAP.replace("class: erp\n", ""), "sap.yaml", None);
    assert!(errors(&f).iter().any(|m| m.contains("`class` is required")), "{f:?}");
    let (_, f) = Part::load(&SAP.replace("class: erp", "class: db"), "sap.yaml", None);
    assert!(errors(&f).iter().any(|m| m.contains("class `db` is not a provider class")), "{f:?}");
    let (_, f) = Part::load(&SAP.replace("class: erp", "class: erp\nalso: [erp, workflow, workflow, nope]"), "sap.yaml", None);
    let e = errors(&f);
    for want in ["`erp` is the primary class", "`workflow` is listed twice", "also: `nope` is not a provider class"] {
        assert!(e.iter().any(|m| m.contains(want)), "{want}: {e:?}");
    }
    let (p, f) = Part::load(&SAP.replace("class: erp", "class: erp\nalso: [workflow]"), "sap.yaml", None);
    assert!(errors(&f).is_empty(), "{f:?}");
    assert_eq!(p.unwrap().also, ["workflow"]);
}

#[test]
fn the_catalogue_carries_the_class() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    write(&r.join("wfen/specs/extension-points.yaml"), WFEN_POINTS);
    write(
        &r.join("wfen/specs/providers/kubernetes.yaml"),
        "provider: kubernetes\ntitle: Kubernetes\nvendor: CNCF\nwhat: jobs\nclass: container\nsubclass: orchestrator\nalso: [workload]\nversion: 1.0.0\nstate: live\nlicence: MIT\ncontributes:\n  - {point: wfen.runner, name: kubernetes, load: builtin, crate: c}\n",
    );
    let cat = fleet(r);
    let provs = cat.providers();
    let k = &provs["kubernetes"];
    assert_eq!(k.class().as_deref(), Some("container"));
    assert!(k.in_class("workload") && k.in_class("container") && !k.in_class("database"));
    let v = cat.to_value(Some(r));
    assert_eq!(v["providers"]["kubernetes"]["class"], "container");
    assert_eq!(v["providers"]["kubernetes"]["also"][0], "workload");
    assert!(v["providers"]["kubernetes"]["parts"][0]["part"].get("class").is_none(), "said once, on the provider");
    let cls = v["classes"].as_array().unwrap();
    assert_eq!(cls.len(), classes().len());
    let ct = cls.iter().find(|c| c["key"] == "container").unwrap();
    assert_eq!(ct["providers"][0], "kubernetes");
    let wl = cls.iter().find(|c| c["key"] == "workload").unwrap();
    assert_eq!((wl["providers"].as_array().unwrap().len(), wl["also"][0].as_str()), (0, Some("kubernetes")));
    assert_eq!(ct["fabrics"], serde_json::json!(["ctr"]), "the class carries its fabric families");
    // class › subclass › product
    assert_eq!(v["providers"]["kubernetes"]["subclass"], "orchestrator");
    assert!(v["providers"]["kubernetes"]["parts"][0]["part"].get("subclass").is_none(), "said once, on the provider");
    let subs = ct["subclasses"].as_array().unwrap();
    let orc = subs.iter().find(|s| s["key"] == "orchestrator").unwrap();
    assert_eq!((orc["providers"][0].as_str(), orc["fabrics"][0].as_str()), (Some("kubernetes"), Some("orc")));
    let erp = cls.iter().find(|c| c["key"] == "erp").unwrap();
    assert!(erp.get("subclasses").is_none(), "a class without subclasses carries none");
}

#[test]
fn supports_names_the_product_versions_and_what_was_tested() {
    let t = SAP.replace("version: 1.0.0\n", "version: 1.0.0\nsupports: [\"S/4HANA 2022 (tested)\", \"S/4HANA 2023\", \"ECC 6.0 EhP8\"]\n");
    let (p, f) = Part::load(&t, "sap.yaml", Some("sap"));
    assert!(errors(&f).is_empty(), "{f:?}");
    let p = p.unwrap();
    assert_eq!(p.version, "1.0.0", "version stays the part's own");
    assert_eq!(p.supports.len(), 3);
    assert_eq!(p.tested(), ["S/4HANA 2022"]);
    assert_eq!(supports_entry("ECC 6.0 EhP8"), ("ECC 6.0 EhP8", false));
    // serialized (aoex prvd … --format json, the catalogue) as written
    let v = serde_json::to_value(&p).unwrap();
    assert_eq!(v["supports"][0], "S/4HANA 2022 (tested)");
    // absent = not serialized
    let v = serde_json::to_value(Part::parse(SAP, "t").unwrap()).unwrap();
    assert!(v.get("supports").is_none());
}

#[test]
fn the_rules_of_supports() {
    let bad = |list: &str, state: &str| {
        let t = SAP.replace("version: 1.0.0\n", &format!("version: 1.0.0\nsupports: {list}\n")).replace("state: partial", &format!("state: {state}"));
        errors(&Part::load(&t, "sap.yaml", None).1)
    };
    assert!(bad("[\"\"]", "partial").iter().any(|m| m.contains("is not a product version")));
    assert!(bad("[\" PG 16\"]", "partial").iter().any(|m| m.contains("is not a product version")));
    assert!(bad("[\"PG 16(tested)\"]", "partial").iter().any(|m| m.contains("ends in exactly `(tested)`")));
    assert!(bad("[\"PG 16 (Tested)\"]", "partial").iter().any(|m| m.contains("ends in exactly")));
    assert!(bad("[\"PG 16\", \"PG 16 (tested)\"]", "partial").iter().any(|m| m.contains("listed twice")));
    assert!(bad("[\"PG 16\"]", "live").iter().any(|m| m.contains("a live part names the versions its proof ran on")));
    assert!(bad("[\"PG 16 (tested)\"]", "planned").iter().any(|m| m.contains("nothing of it ran")));
    assert!(bad("[\"PG 16 (tested)\"]", "stub").iter().any(|m| m.contains("nothing of it ran")));
    assert!(bad("[\"PG 16 (tested)\", \"PG 17\"]", "live").is_empty());
    assert!(bad("[\"PG 16\"]", "partial").is_empty());
}

#[test]
fn the_provider_joins_the_supports_of_its_parts() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    write(&r.join("wfen/specs/extension-points.yaml"), WFEN_POINTS);
    write(
        &r.join("wfen/specs/providers/kubernetes.yaml"),
        "provider: kubernetes\ntitle: Kubernetes\nvendor: CNCF\nwhat: jobs\nclass: workload\nsubclass: clusters\nversion: 0.1.0\nsupports: [\"Kubernetes 1.30\", \"Kubernetes 1.34\"]\nstate: partial\nlicence: MIT\ncontributes:\n  - {point: wfen.runner, name: kubernetes, load: builtin, crate: c}\n",
    );
    write(
        &r.join("wfyy/specs/providers/kubernetes.yaml"),
        "provider: kubernetes\nclass: workload\nsubclass: clusters\nversion: 1.0.0\nsupports: [\"Kubernetes 1.34 (tested)\", \"OpenShift 4.16\"]\nstate: live\nlicence: MIT\ncontributes:\n  - {point: wfen.runner, name: kubernetes-two, load: builtin, crate: c}\n",
    );
    let cat = fleet(r);
    let provs = cat.providers();
    assert_eq!(provs["kubernetes"].supports(), ["Kubernetes 1.30", "Kubernetes 1.34 (tested)", "OpenShift 4.16"]);
    let v = cat.to_value(Some(r));
    assert_eq!(v["providers"]["kubernetes"]["supports"][1], "Kubernetes 1.34 (tested)");
}

// ── the delivery forms (§2.1f) ─────────────────────────────────────────

const PG: &str = "provider: postgresql\ntitle: PostgreSQL\nvendor: PGDG\nwhat: a database\nclass: database\nsubclass: relational\nversion: 0.1.0\nstate: partial\nlicence: Proprietary\ncontributes:\n  - {point: migr.target, name: postgresql, load: builtin, crate: migr-db}\n";

const PG_RECIPE: &str = "recipe: postgresql\nform: container\nimage: \"docker.io/library/postgres:{tag}\"\nports: [\"127.0.0.1:{port}:5432/tcp\"]\nvolumes: [\"{name}-data:/var/lib/postgresql/data\"]\nenv: {POSTGRES_DB: \"{database}\"}\nsecrets:\n  password: {env: POSTGRES_PASSWORD_FILE, path: /run/secrets/pg, what: the owner's password}\nsettings:\n  tag: {default: 16.10-alpine, what: the image tag}\n  port: {default: 5433, what: the host port}\n  database: {default: migr, what: the database}\nhealth: {kind: exec, command: \"pg_isready -d {database}\", timeout: 60}\nendpoint: \"postgresql://127.0.0.1:{port}/{database}\"\n";

// tests: list instances, show instance
#[test]
fn a_part_without_delivery_is_external() {
    let (p, f) = Part::load(PG, "postgresql.yaml", Some("postgresql"));
    assert!(errors(&f).is_empty(), "{f:?}");
    let p = p.unwrap();
    assert_eq!(p.delivery.forms(), vec![Form::External]);
    assert!(p.delivery.declared().is_empty() && p.delivery.offers(Form::External) && !p.delivery.offers(Form::Container));
    // and it is written back without the key
    assert!(!serde_yaml::to_string(&p).unwrap().contains("delivery"));
}

// tests: provision, set instance
#[test]
fn a_part_declares_the_forms_it_can_be_provided_in() {
    let t = format!("{PG}delivery:\n  container: {{recipe: specs/provision/postgresql.container.yaml}}\n  vm: {{recipe: specs/provision/postgresql.vm.yaml, note: EL9}}\n  external: {{}}\n");
    let (p, f) = Part::load(&t, "postgresql.yaml", Some("postgresql"));
    assert!(errors(&f).is_empty(), "{f:?}");
    let p = p.unwrap();
    assert_eq!(p.delivery.forms(), vec![Form::Container, Form::Vm, Form::External]);
    assert_eq!(p.delivery.get(Form::Container).unwrap().recipe.as_deref(), Some("specs/provision/postgresql.container.yaml"));
    assert_eq!((Form::Container.runs_on(), Form::Vm.runs_on(), Form::External.runs_on()), (Some("vcft"), Some("vvft"), None));
    // only what is declared is offered: a container-only part is not external
    let (p, _) = Part::load(&format!("{PG}delivery:\n  container: {{recipe: specs/provision/x.yaml}}\n"), "postgresql.yaml", None);
    assert_eq!(p.unwrap().delivery.forms(), vec![Form::Container]);
}

#[test]
fn the_rules_of_delivery() {
    let bad = |d: &str| errors(&Part::load(&format!("{PG}delivery:{d}"), "postgresql.yaml", None).1);
    assert!(bad("\n  container: {}\n").iter().any(|m| m.contains("delivery.container: `recipe:` is required") && m.contains("vcft")), "{:?}", bad("\n  container: {}\n"));
    assert!(bad("\n  vm: {}\n").iter().any(|m| m.contains("delivery.vm: `recipe:` is required") && m.contains("vvft")));
    assert!(bad("\n  external: {recipe: specs/provision/x.yaml}\n").iter().any(|m| m.contains("an external system has no recipe")));
    assert!(bad("\n  container: {recipe: ../other/x.yaml}\n").iter().any(|m| m.contains("not a YAML file of the family")));
    assert!(bad("\n  container: {recipe: /etc/x.yaml}\n").iter().any(|m| m.contains("not a YAML file of the family")));
    assert!(bad("\n  container: {recipe: specs/provision/x.sh}\n").iter().any(|m| m.contains("not a YAML file of the family")));
    assert!(bad("\n  appliance: {}\n").iter().any(|m| m.contains("unknown form `appliance`")));
    assert!(bad("\n  container: {recipe: specs/provision/x.yaml, image: y}\n").iter().any(|m| m.contains("delivery.container: unknown key `image`")));
    assert!(bad(" [container]\n").iter().any(|m| m.contains("a mapping of forms")));
    assert!(bad(" {}\n").iter().any(|m| m.contains("names no form")));
    assert!(bad("\n  external: true\n").iter().any(|m| m.contains("delivery.external: a mapping")));
}

// tests: provision, deprovision
#[test]
fn a_recipe_is_checked() {
    let (r, f) = Recipe::load(PG_RECIPE, "r.yaml", Some("postgresql"), Some(Form::Container));
    assert!(errors(&f).is_empty(), "{f:?}");
    let r = r.unwrap();
    assert_eq!(r.default_name(), "ao-postgresql");
    // a number where a text is meant is its text
    assert_eq!(r.settings["port"].default.as_deref(), Some("5433"));
    let words: std::collections::BTreeMap<String, String> = [("port", "5433"), ("database", "migr")].into_iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    assert_eq!(recipe::fill(r.endpoint.as_deref().unwrap(), &words), "postgresql://127.0.0.1:5433/migr");
    assert_eq!(recipe::placeholders("a {x} b {y-1} {} {Not}"), vec!["x".to_string(), "y-1".to_string()]);

    let bad = |text: &str, form: Form| errors(&Recipe::load(text, "r.yaml", Some("postgresql"), Some(form)).1);
    let e = bad(&PG_RECIPE.replace("recipe: postgresql", "recipe: mariadb"), Form::Container);
    assert!(e.iter().any(|m| m.contains("it is the recipe of `mariadb`")), "{e:?}");
    let e = bad(PG_RECIPE, Form::Vm);
    assert!(e.iter().any(|m| m.contains("delivery.vm names it, but its form is container")), "{e:?}");
    let e = bad(&PG_RECIPE.replace("postgres:{tag}", "postgres:latest"), Form::Container);
    assert!(e.iter().any(|m| m.contains("is not pinned")), "{e:?}");
    let e = bad(&PG_RECIPE.replace("postgres:{tag}", "postgres"), Form::Container);
    assert!(e.iter().any(|m| m.contains("is not pinned")), "{e:?}");
    assert!(bad(&PG_RECIPE.replace("docker.io/library/postgres:{tag}", "docker.io/library/postgres@sha256:abc"), Form::Container).is_empty());
    let e = bad(&PG_RECIPE.replace("{database}\"}", "{schema}\"}"), Form::Container);
    assert!(e.iter().any(|m| m.contains("env.POSTGRES_DB: `{schema}` is no setting")), "{e:?}");
    let e = bad(&PG_RECIPE.replace("env: {POSTGRES_DB: \"{database}\"}", "env: {POSTGRES_PASSWORD: hunter2}"), Form::Container);
    assert!(e.iter().any(|m| m.contains("a secret is never written into a recipe")), "{e:?}");
    let e = bad(&PG_RECIPE.replace("health: {kind: exec, command: \"pg_isready -d {database}\", timeout: 60}\n", ""), Form::Container);
    assert!(e.iter().any(|m| m.contains("`health` is required")), "{e:?}");
    let e = bad(&PG_RECIPE.replace("kind: exec", "kind: ping"), Form::Container);
    assert!(e.iter().any(|m| m.contains("health.kind `ping`")), "{e:?}");
    let e = bad(&format!("{PG_RECIPE}disks: [\"default:20GiB\"]\n"), Form::Container);
    assert!(e.iter().any(|m| m.contains("`disks` does not belong to a container recipe")), "{e:?}");
    let e = bad(&format!("{PG_RECIPE}args: \"-c x\"\ncommand: \"postgres\"\n"), Form::Container);
    assert!(e.iter().any(|m| m.contains("one of them")), "{e:?}");
    let e = bad(&PG_RECIPE.replace("form: container", "form: external"), Form::Container);
    assert!(e.iter().any(|m| m.contains("form external has no recipe")), "{e:?}");
    let e = bad(&PG_RECIPE.replace("path: /run/secrets/pg,", "path: /run/secrets/pg, template: \"password=x\","), Form::Container);
    assert!(e.iter().any(|m| m.contains("`template` holds no `{secret}`")), "{e:?}");

    // a VM recipe: its own keys, no container's, no exec check
    let vm = "recipe: postgresql\nform: vm\nimage: \"vmimage://{platform}/{pool}/el9.qcow2\"\ncpus: 2\nmemory: 4GiB\ndisks: [\"{pool}:40GiB\"]\nnics: [user]\nsettings:\n  pool: {default: vvft-images, what: the pool}\nhealth: {kind: none}\n";
    assert!(bad(vm, Form::Vm).is_empty(), "{:?}", bad(vm, Form::Vm));
    let e = bad(&vm.replace("health: {kind: none}", "health: {kind: exec, command: \"true\"}\nvolumes: [a:/b]"), Form::Vm);
    assert!(e.iter().any(|m| m.contains("kind exec is a container's")) && e.iter().any(|m| m.contains("`volumes` does not belong to a vm recipe")), "{e:?}");
}

// tests: provision, check
#[test]
fn check_wants_the_recipe_in_the_family() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    write(&r.join("migr/Cargo.toml"), "");
    write(&r.join("migr/specs/extension-points.yaml"), "family: migr\npoints:\n  - {id: migr.target, contract: 1, what: a migration target, external: false}\n");
    write(&r.join("migr/specs/providers/postgresql.yaml"), &format!("{PG}delivery:\n  container: {{recipe: specs/provision/postgresql.container.yaml}}\n  external: {{}}\n"));
    // the recipe is not there: an error that names the family
    let cat = fleet(r);
    let e = errors(&cat.check(None));
    assert!(e.iter().any(|m| m.contains("delivery.container: the recipe `specs/provision/postgresql.container.yaml` is not a file of family migr")), "{e:?}");
    // there, and sound: no finding; the provider offers both forms
    write(&r.join("migr/specs/provision/postgresql.container.yaml"), PG_RECIPE);
    let cat = fleet(r);
    assert!(errors(&cat.check(None)).is_empty(), "{:?}", cat.check(None));
    let provs = cat.providers();
    let p = &provs["postgresql"];
    assert_eq!(p.delivery(), vec![Form::Container, Form::External]);
    assert_eq!(p.recipes(Form::Container).len(), 1);
    assert!(p.recipes(Form::Vm).is_empty());
    let l = p.recipes(Form::Container)[0];
    assert_eq!(l.root(), r.join("migr"));
    assert_eq!(l.recipe_file(Form::Container).unwrap(), r.join("migr/specs/provision/postgresql.container.yaml"));
    assert_eq!(cat.to_value(Some(r))["providers"]["postgresql"]["delivery"], serde_json::json!(["container", "external"]));
    // there, and unsound: the recipe's own findings
    write(&r.join("migr/specs/provision/postgresql.container.yaml"), &PG_RECIPE.replace("postgres:{tag}", "postgres:latest"));
    let e = errors(&fleet(r).check(None));
    assert!(e.iter().any(|m| m.contains("is not pinned")), "{e:?}");
    // a provider no part declares a delivery for is external
    write(&r.join("migr/specs/providers/postgresql.yaml"), PG);
    assert_eq!(fleet(r).providers()["postgresql"].delivery(), vec![Form::External]);
}

// tests: set instance, list instances, show instance, connect, deprovision
#[test]
fn an_instance_is_the_form_an_estate_uses() {
    let d = tempfile::tempdir().unwrap();
    let home = d.path();
    assert!(Instance::find(home, Some("migr"), "postgresql").unwrap().is_none());
    // the estate's
    let mut i = Instance::new("postgresql", Form::Container);
    assert!(i.validate().iter().any(|m| m.contains("`platform` is required") && m.contains("vcft")), "{:?}", i.validate());
    i.platform = Some("podman:///user".into());
    i.target = Some("podman:///user/ao-postgresql".into());
    i.health = Some(InstanceHealth { status: "ok".into(), at: "2026-11-26T00:00:00Z".into(), detail: String::new() });
    i.provisioned = Some(Stamp { at: "2026-11-26T00:00:00Z".into(), by: "op".into() });
    let estate = Instance::file(home, InstanceScope::Estate, None, "postgresql");
    assert_eq!(estate, home.join("config/providers/postgresql/instance.yaml"));
    i.write(&estate).unwrap();
    let (got, scope, file) = Instance::find(home, Some("migr"), "postgresql").unwrap().unwrap();
    assert_eq!((got, scope, file), (i.clone(), InstanceScope::Estate, estate.clone()));
    // one family's own wins for that family
    let mut ext = Instance::new("postgresql", Form::External);
    assert!(ext.validate().iter().any(|m| m.contains("`endpoint` or `connection` is required")));
    ext.endpoint = Some("db1.example.com:5432".into());
    ext.credentials = Some("env:PG_PASSWORD".into());
    let own = Instance::file(home, InstanceScope::Family, Some("migr"), "postgresql");
    assert_eq!(own, home.join("config/migr/providers/postgresql/instance.yaml"));
    ext.write(&own).unwrap();
    assert_eq!(Instance::find(home, Some("migr"), "postgresql").unwrap().unwrap().0.form, Form::External);
    assert_eq!(Instance::find(home, Some("disc"), "postgresql").unwrap().unwrap().0.form, Form::Container);
    assert_eq!(Instance::find(home, None, "postgresql").unwrap().unwrap().0.form, Form::Container);
    let all = Instance::all(home);
    assert_eq!(all.iter().map(|(s, f, _, i)| (s.as_str(), f.clone(), i.as_ref().unwrap().form)).collect::<Vec<_>>(), vec![("estate", None, Form::Container), ("family", Some("migr".to_string()), Form::External)]);
    // what a form refuses
    ext.platform = Some("podman:///user".into());
    assert!(ext.validate().iter().any(|m| m.contains("AO does not run an external system")));
    ext.platform = None;
    ext.credentials = Some("hunter2".into());
    assert!(ext.validate().iter().any(|m| m.contains("never the secret")) && ext.write(&own).is_err());
    ext.credentials = None;
    ext.connection = Some("postgresql".into());
    assert!(ext.validate().iter().any(|m| m.contains("is not <type>/<name>")));
    i.connection = Some("postgresql/main".into());
    assert!(i.validate().iter().any(|m| m.contains("belong to an external system")));
    // the file is its directory's provider's
    write(&home.join("config/providers/mariadb/instance.yaml"), "provider: postgresql\nform: external\nendpoint: x:1\n");
    assert!(Instance::find(home, None, "mariadb").unwrap_err().contains("names provider `postgresql`"));
    for (r, ok) in [("env:A_1", true), ("file:/etc/x", true), ("vault:main/kv/x#password", true), ("env:", false), ("file:x", false), ("secret", false), ("env:A B", false)] {
        assert_eq!(instance::is_reference(r), ok, "{r}");
    }
}

// ── the licence the vendor's product needs ─────────────────────────────

const NEEDS: &str = "product_licence:\n  product: example-backup\n  kinds: [perpetual, evaluation]\n  evaluation: {possible: true, days: 90, extensions: 1, extension_days: 30}\n  source: https://vendor.example.org/evaluation\n";

#[test]
fn the_products_licence_is_apart_from_the_codes() {
    let p = Part::load(SAP, "sap.yaml", None).0.unwrap();
    assert!(p.product_licence.is_none(), "not recorded");
    assert!(!serde_yaml::to_string(&p).unwrap().contains("product_licence"));
    let (p, f) = Part::load(&format!("{SAP}{NEEDS}"), "sap.yaml", None);
    assert!(errors(&f).is_empty(), "{f:?}");
    let p = p.unwrap();
    assert_eq!(p.licence, Licence::Proprietary);
    let l = p.product_licence.unwrap();
    assert!(l.to_be_held());
    assert_eq!((l.product.as_str(), l.evaluation.as_ref().unwrap().days), ("example-backup", Some(90)));
    // a product also to be had free of charge is not one that must be licensed
    assert!(!ProductLicence { kinds: vec![LicenceKind::Subscription, LicenceKind::OpenSource], ..l }.to_be_held());
}

#[test]
fn the_rules_of_the_products_licence() {
    let bad = |from: &str, to: &str, want: &str| {
        let t = NEEDS.replace(from, to);
        assert_ne!(t, NEEDS, "{from}");
        let e = errors(&Part::load(&format!("{SAP}{t}"), "sap.yaml", None).1);
        assert!(e.iter().any(|m| m.contains(want)), "{from} → {to}: {e:?}");
    };
    bad("source: https://vendor.example.org/evaluation", "source: the salesman", "`source` is required");
    bad("product: example-backup", "product: Example Backup", "`product`");
    bad("kinds: [perpetual, evaluation]", "kinds: []", "`kinds` is required");
    bad("kinds: [perpetual, evaluation]", "kinds: [perpetual, perpetual]", "listed twice");
    bad("kinds: [perpetual, evaluation]", "kinds: [rented]", "rented");
    bad("possible: true", "possible: false", "not possible");
    bad("days: 90", "days: 0", "starts at 1");
    bad("extensions: 1", "extensions: 0", "without an extension");
    bad("days: 90", "weeks: 12", "weeks");
}

#[test]
fn the_parts_of_a_provider_record_one_licence() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path();
    write(&r.join("wfen/specs/extension-points.yaml"), WFEN_POINTS);
    let part = |name: &str| format!("provider: k\ntitle: K\nvendor: V\nwhat: w\nclass: workload\nsubclass: clusters\nversion: 1.0.0\nstate: partial\nlicence: MIT\ncontributes:\n  - {{point: wfen.runner, name: {name}, load: builtin, crate: c}}\n");
    write(&r.join("wfen/specs/providers/k.yaml"), &part("k"));
    write(&r.join("wfyy/specs/providers/k.yaml"), &format!("{}{NEEDS}", part("k-two")));
    let cat = fleet(r);
    assert_eq!(cat.providers()["k"].product_licence().unwrap().product, "example-backup", "the part that records it speaks for the provider");
    assert!(errors(&cat.check(None)).is_empty(), "{:?}", cat.check(None));
    assert_eq!(cat.to_value(Some(r))["providers"]["k"]["product_licence"]["kinds"][0], "perpetual");
    write(&r.join("wfen/specs/providers/k.yaml"), &format!("{}{}", part("k"), NEEDS.replace("days: 90", "days: 60")));
    assert!(errors(&fleet(r).check(None)).iter().any(|m| m.contains("different product licences")));
}

/// A REGISTERED PROVIDER (`aoex prvd add provider`): a drop-in that names
/// an outside system and contributes nothing yet reads clean as a drop-in
/// and is refused as a part shipped with a family.
// tests: add provider, check, show
#[test]
fn a_registered_provider_is_a_drop_in_without_a_contribution() {
    let part = Part::registered("acme-backup", "Acme Backup", "Acme Corp", "a workflow system: yes", "workflow", None);
    let text = part.drop_in_text().unwrap();
    assert!(text.starts_with("# The provider acme-backup"), "{text}");
    for want in ["provider: acme-backup\n", "title: Acme Backup\n", "vendor: Acme Corp\n", "class: workflow\n", "version: 0.1.0\n", "state: planned\n", "licence: Proprietary\n", "contributes: []\n", "delivery:\n  external: {}\n"] {
        assert!(text.contains(want), "{want}: {text}");
    }
    // it reads back as the same part, clean as a drop-in
    let (back, f) = Part::load_as(&text, "provider.yaml", Some("acme-backup"), true);
    assert_eq!(back.as_ref(), Some(&part));
    assert!(f.is_empty(), "{f:?}");
    assert_eq!(part.delivery.forms(), vec![Form::External]);
    // a part shipped with a family contributes
    let (_, f) = Part::load(&text, "acme-backup.yaml", Some("acme-backup"));
    assert!(f.iter().any(|x| x.message.contains("contributes is empty")), "{f:?}");
    // the other rules hold for a drop-in too: the class list, the subclass of a class that has them
    let bad = Part::registered("acme", "A", "A", "a", "no-such-class", None);
    assert!(bad.validate_as("x", None, true).iter().any(|x| x.message.contains("is not a provider class")));
    let bad = Part::registered("acme", "A", "A", "a", "storage", None);
    assert!(bad.validate_as("x", None, true).iter().any(|x| x.message.contains("`subclass` is required")));
    let bad = Part::registered("acme", "A", "A", "a", "storage", Some("no-such"));
    assert!(bad.validate_as("x", None, true).iter().any(|x| x.message.contains("is not a subclass of `storage`")));
    assert!(Part::registered("acme", "A", "A", "a", "storage", Some("object")).validate_as("x", None, true).is_empty());

    // in an installation: found as a shared drop-in, the check clean
    let d = tempfile::tempdir().unwrap();
    let h = d.path();
    write(&h.join("prvd/providers/acme-backup/provider.yaml"), &text);
    let cat = installed(h);
    let p = cat.providers();
    assert_eq!(p["acme-backup"].parts[0].source, Source::Shared);
    assert_eq!(p["acme-backup"].parts[0].family, "prvd");
    let none: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let f = cat.check(Some(&none));
    assert!(f.iter().all(|x| x.level != Level::Error), "{f:?}");
}
