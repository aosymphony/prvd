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
    for k in ["workflow", "workload", "database", "identity", "ai", "erp"] {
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
