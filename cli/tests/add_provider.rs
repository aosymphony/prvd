//! `aoex-prvd add provider` end to end: a scratch installation in a
//! temporary directory — never the live estate.

use std::path::Path;
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_aoex-prvd");

fn run(home: &Path, args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .env("AO_HOME", home.join("appl"))
        .env("AO_DATA", home.join("data"))
        .env_remove("AO_FORMER_AS_OF")
        .env_remove("AO_OUTPUT")
        .env_remove("AO_MODE")
        .env_remove("AO_DRY_RUN")
        .env_remove("AO_CONNECTIONS_DIR")
        .output()
        .unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn json(o: &Output) -> serde_json::Value {
    serde_json::from_str(&out(o)).unwrap_or_else(|e| panic!("{e}: {} {}", out(o), err(o)))
}

const ADD: &[&str] = &[
    "add", "provider", "--id", "acme-s3", "--title", "Acme S3", "--vendor", "Acme Corp", "--class", "storage", "--subclass", "object", "--what", "an object store", "--endpoint",
    "https://s3.example.com", "--credentials", "env:ACME_S3_SECRET",
];

fn with<'a>(more: &[&'a str]) -> Vec<&'a str> {
    ADD.iter().copied().chain(more.iter().copied()).collect()
}

/// The whole life of a registered provider: the dry run writes nothing, the
/// real run writes the drop-in and its instance, `show` · `check` · `status`
/// read it, it is inactive until `activate`, a second add is refused.
// tests: add provider, show, check, status, activate, show instance
#[test]
fn a_provider_is_added_read_and_inactive_until_activated() {
    let d = tempfile::tempdir().unwrap();
    let h = d.path();
    std::fs::create_dir_all(h.join("appl")).unwrap();
    let part = h.join("appl/prvd/providers/acme-s3/provider.yaml");
    let inst = h.join("appl/config/providers/acme-s3/instance.yaml");

    // the dry run: the path and the YAML of both files, nothing written
    let o = run(h, &with(&["--dry-run", "true"]));
    assert!(o.status.success(), "{}", err(&o));
    let t = out(&o);
    assert!(t.contains("DRY RUN: nothing written") && t.contains(part.to_str().unwrap()) && t.contains("  provider: acme-s3\n") && t.contains("  credentials: env:ACME_S3_SECRET\n"), "{t}");
    assert!(!h.join("appl/prvd").exists() && !h.join("appl/config").exists() && !h.join("data/state").exists());
    // the latch is a dry run too
    let o = Command::new(BIN).args(with(&["--output", "json"])).env("AO_HOME", h.join("appl")).env("AO_DATA", h.join("data")).env("AO_DRY_RUN", "1").env_remove("AO_OUTPUT").env_remove("AO_MODE").output().unwrap();
    assert!(o.status.success(), "{}", err(&o));
    assert!(!h.join("appl/prvd").exists(), "{}", out(&o));

    // the real run
    let o = run(h, &with(&["--output", "json"]));
    assert!(o.status.success(), "{}", err(&o));
    let v = json(&o);
    assert_eq!((v["written"].as_bool(), v["active"].as_bool(), v["family"].as_str()), (Some(true), Some(false), Some("prvd")), "{v}");
    assert_eq!(v["file"].as_str(), part.to_str());
    assert_eq!(v["activate"], "aoex prvd activate --provider acme-s3 --family prvd");
    let text = std::fs::read_to_string(&part).unwrap();
    assert_eq!(v["yaml"].as_str(), Some(text.as_str()));
    for want in ["provider: acme-s3\n", "title: Acme S3\n", "vendor: Acme Corp\n", "what: an object store\n", "class: storage\n", "subclass: object\n", "state: planned\n", "contributes: []\n", "delivery:\n  external: {}\n"] {
        assert!(text.contains(want), "{want}: {text}");
    }
    let itext = std::fs::read_to_string(&inst).unwrap();
    assert!(itext.contains("form: external\n") && itext.contains("endpoint: https://s3.example.com\n") && itext.contains("credentials: env:ACME_S3_SECRET\n"), "{itext}");

    // show, check, show instance read it
    let v = json(&run(h, &["show", "--provider", "acme-s3", "--output", "json"]));
    assert_eq!((v["title"].as_str(), v["class"].as_str(), v["subclass"].as_str(), v["scope"].as_str()), (Some("Acme S3"), Some("storage"), Some("object"), Some("shared")), "{v}");
    let o = run(h, &["check", "--provider", "acme-s3", "--output", "json"]);
    assert!(o.status.success(), "{}", out(&o));
    let v = json(&o);
    assert_eq!((v["parts"].as_u64(), v["errors"].as_u64()), (Some(1), Some(0)), "{v}");
    let v = json(&run(h, &["show", "instance", "--provider", "acme-s3", "--output", "json"]));
    assert_eq!((v["form"].as_str(), v["endpoint"].as_str(), v["credentials"].as_str()), (Some("external"), Some("https://s3.example.com"), Some("env:ACME_S3_SECRET")), "{v}");

    // inactive: no decision, nothing recorded — until activate (the family of a shared drop-in is prvd)
    let v = json(&run(h, &["status", "--provider", "acme-s3", "--output", "json"]));
    assert_eq!((v["providers"][0]["state"].as_str(), v["providers"][0]["family"].as_str()), (Some("configured"), Some("prvd")), "{v}");
    assert!(v["providers"][0]["decision"].is_null(), "{v}");
    assert!(!h.join("data/state/prvd/lifecycle.json").exists());
    let o = run(h, &["activate", "--provider", "acme-s3", "--family", "prvd"]);
    assert!(o.status.success() && out(&o).contains("acme-s3 in prvd: inactive → active"), "{} {}", out(&o), err(&o));
    let v = json(&run(h, &["status", "--provider", "acme-s3", "--output", "json"]));
    assert_eq!((v["providers"][0]["state"].as_str(), v["providers"][0]["decision"].as_str()), (Some("active"), Some("active")), "{v}");

    // a second add is refused, also as a dry run; the files stay
    for more in [&[][..], &["--dry-run", "true"][..]] {
        let o = run(h, &with(more));
        assert_eq!(o.status.code(), Some(4), "{}", err(&o));
        assert!(err(&o).contains("provider `acme-s3` exists") && out(&o).is_empty(), "{}", err(&o));
    }
    assert_eq!(std::fs::read_to_string(&part).unwrap(), text);
    let audit = std::fs::read_to_string(h.join("data/state/prvd/instances.jsonl")).unwrap();
    assert_eq!(audit.matches("\"verb\":\"add provider\"").count(), 1, "{audit}");
}

fn add_call(h: &Path, id: &str, class: &str, more: &[&str]) -> Output {
    let mut a = vec!["add", "provider", "--id", id, "--title", "T", "--vendor", "V", "--class", class, "--what", "w", "--endpoint", "https://x.example.com"];
    a.extend_from_slice(more);
    run(h, &a)
}

/// The refusals write nothing and never repeat a secret: credentials that
/// are no reference, an id that is none, a class outside the class list, a
/// provider a family ships.
// tests: add provider
#[test]
fn the_refusals_write_nothing_and_never_repeat_a_secret() {
    let d = tempfile::tempdir().unwrap();
    let h = d.path();
    std::fs::create_dir_all(h.join("appl/wfen/specs/providers")).unwrap();
    std::fs::write(
        h.join("appl/wfen/specs/providers/slurm.yaml"),
        "provider: slurm\ntitle: Slurm\nvendor: SchedMD\nwhat: HPC\nclass: workload\nsubclass: hpc-batch\nversion: 1.0.0\nstate: live\nlicence: Proprietary\ncontributes:\n  - {point: wfen.runner, name: slurm, load: builtin, crate: c}\n",
    )
    .unwrap();
    let add = |id: &str, class: &str, more: &[&str]| add_call(h, id, class, more);
    for secret in ["hunter2-secret", "password=hunter2-secret", "env:TOKEN hunter2-secret", "file:hunter2-secret", "vault:hunter2-secret"] {
        for output in ["text", "json"] {
            let o = add("acme", "workflow", &["--credentials", secret, "--output", output]);
            assert_eq!(o.status.code(), Some(2), "{secret}");
            assert!(err(&o).contains("never the secret itself"), "{}", err(&o));
            assert!(!err(&o).contains("hunter2") && !out(&o).contains("hunter2"), "{secret}: {} {}", out(&o), err(&o));
        }
    }
    let o = add("Acme_Flow", "workflow", &[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("not a provider id"), "{}", err(&o));
    let o = add("acme", "no-such-class", &[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("is not a provider class"), "{}", err(&o));
    let o = add("acme", "storage", &["--subclass", "no-such"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("is not a subclass of `storage`"), "{}", err(&o));
    let o = add("acme", "storage", &[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("`subclass` is required"), "{}", err(&o));
    // a provider a family ships
    let o = add("slurm", "workflow", &[]);
    assert_eq!(o.status.code(), Some(4));
    assert!(err(&o).contains("provider `slurm` exists — shipped with family wfen"), "{}", err(&o));
    // a checkout is never written into
    let o = add("acme", "workflow", &["--fleet-root", h.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
    assert!(!h.join("appl/prvd").exists() && !h.join("appl/config").exists() && !h.join("data/state").exists());
}
