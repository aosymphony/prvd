//! `aoex-prvd` end to end: a fleet checkout and an installation built in a
//! temporary directory — never the live estate.

use std::path::Path;
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_aoex-prvd");

fn write(p: &Path, text: &str, mode: u32) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).unwrap();
    }
}

fn run(args: &[&str]) -> Output {
    Command::new(BIN).args(args).env_remove("AO_HOME").env_remove("AO_OUTPUT").env_remove("AO_MODE").env_remove("AO_CONNECTIONS_DIR").output().unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

const POINTS: &str = "family: wfen\npoints:\n  - {id: wfen.runner, contract: 1, what: runs one step, external: false}\n";
const SLURM: &str = "provider: slurm\ntitle: Slurm\nvendor: SchedMD\nwhat: HPC\nversion: 1.0.0\nstate: live\nlicence: Proprietary\ncontributes:\n  - {point: wfen.runner, name: slurm, load: builtin, crate: wfen-lib-runner-slurm}\n";
const SAP: &str = "provider: sap\ntitle: SAP\nvendor: SAP SE\nwhat: XBP\nversion: 1.0.0\nstate: partial\nlicence: Proprietary\nconnections: [sap]\nrequires: {protocol: [1]}\ncertification: [{by: SAP ICC, version: 1.0.0, status: planned}]\ncontributes:\n  - {point: wfen.runner, name: sap, load: external, exec: {program: aoex-sapi, args: [prvd]}}\n";

fn fleet(root: &Path) {
    write(&root.join("ao-wfen/Cargo.toml"), "", 0o644);
    write(&root.join("ao-wfen/specs/extension-points.yaml"), POINTS, 0o644);
    write(&root.join("ao-wfen/specs/providers/slurm.yaml"), SLURM, 0o644);
    write(&root.join("ao-sapi/Cargo.toml"), "", 0o644);
    write(&root.join("ao-sapi/specs/providers/sap.yaml"), SAP, 0o644);
}

#[test]
fn list_show_points_over_a_checkout() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path().to_str().unwrap();
    fleet(d.path());
    let o = run(&["list", "--fleet", r]);
    assert!(o.status.success(), "{}", err(&o));
    let t = out(&o);
    assert!(t.contains("slurm") && t.contains("sap") && t.contains("2 contribution(s)"), "{t}");
    let o = run(&["--output", "json", "list", "--fleet", r, "--state", "partial"]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v.as_array().unwrap().len(), 1);
    assert_eq!(v[0]["provider"], "sap");
    assert_eq!(v[0]["scope"], "shared");
    let o = run(&["show", "sap", "--fleet", r]);
    let t = out(&o);
    assert!(t.contains("sap — SAP (SAP SE)") && t.contains("certification: SAP ICC"), "{t}");
    let o = run(&["show", "veeam", "--fleet", r]);
    assert_eq!(o.status.code(), Some(3));
    let o = run(&["points", "--fleet", r]);
    assert!(out(&o).contains("wfen.runner"), "{}", out(&o));
}

#[test]
fn both_command_forms_are_one_command() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path().to_str().unwrap();
    fleet(d.path());
    let a = out(&run(&["wfen", "list", "--fleet", r]));
    let b = out(&run(&["--package", "wfen", "list", "--fleet", r]));
    let c = out(&run(&["wfen", "--fleet", r]));
    assert_eq!(a, b);
    assert_eq!(a, c);
    // the wfen view: its own part, and sap's contribution to wfen.runner
    assert!(a.contains("slurm") && a.contains("sap"), "{a}");
    let s = out(&run(&["sapi", "list", "--fleet", r]));
    assert!(s.contains("sap") && !s.contains("slurm"), "{s}");
    let o = run(&["nosuch", "list", "--fleet", r]);
    assert_eq!(o.status.code(), Some(3), "{}", err(&o));
    assert!(err(&o).contains("no family `nosuch`"));
}

#[test]
fn check_fails_on_an_error_and_names_it() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path().to_str().unwrap();
    fleet(d.path());
    let o = run(&["check", "--fleet", r]);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    // the external part on a host without an adapter: a warning; --strict fails it
    assert!(out(&o).contains("no external adapter"), "{}", out(&o));
    assert_eq!(run(&["check", "--strict", "--fleet", r]).status.code(), Some(1));
    write(&d.path().join("ao-wfen/specs/providers/bad.yaml"), "provider: Bad\nversion: '1.0'\nstate: live\nlicence: MIT\ncontributes:\n  - {point: wfen.nope, name: x, load: builtin}\n", 0o644);
    let o = run(&["check", "--fleet", r]);
    assert_eq!(o.status.code(), Some(1));
    let t = out(&o);
    for want in ["not a lowercase kebab id", "not a semantic version", "needs `crate:`", "named `bad.yaml`"] {
        assert!(t.contains(want), "{want}: {t}");
    }
    // a family named like a verb
    std::fs::create_dir_all(d.path().join("ao-points/specs")).unwrap();
    let t = out(&run(&["check", "slurm", "--fleet", r]));
    assert!(!t.contains("bad.yaml"), "filtered to slurm: {t}");
    let t = out(&run(&["check", "--fleet", r]));
    assert!(t.contains("equals a prvd verb"), "{t}");
}

#[test]
fn the_catalogue_is_generated_and_checked() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path().to_str().unwrap();
    fleet(d.path());
    let f = d.path().join("providers.yaml");
    let fs = f.to_str().unwrap();
    assert!(run(&["catalogue", "--fleet", r, "--out", fs]).status.success());
    let text = std::fs::read_to_string(&f).unwrap();
    assert!(text.starts_with("# THE FLEET'S PROVIDER CATALOGUE — GENERATED"), "{text}");
    assert!(text.contains("ao-sapi/specs/providers/sap.yaml"), "paths are relative: {text}");
    assert!(run(&["catalogue", "--fleet", r, "--out", fs, "--check"]).status.success());
    write(&d.path().join("ao-wfen/specs/providers/slurm.yaml"), &SLURM.replace("1.0.0", "1.1.0"), 0o644);
    let o = run(&["catalogue", "--fleet", r, "--out", fs, "--check"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("is stale"), "{}", err(&o));
    assert_eq!(run(&["catalogue", "--out", fs]).status.code(), Some(2), "needs --fleet");
}

#[test]
fn connections_never_print_a_secret() {
    let d = tempfile::tempdir().unwrap();
    let h = d.path();
    let hs = h.to_str().unwrap();
    write(&h.join("wfen/specs/extension-points.yaml"), POINTS, 0o644);
    write(&h.join("prvd/providers/sap/provider.yaml"), SAP, 0o644);
    let pw = h.join("secrets/PRD.password");
    write(&pw, "hunter2-secret\n", 0o600);
    write(&h.join("config/connections/sap/PRD.yaml"), &format!("transport: mock\nrfc: {{ashost: h, sysnr: '00'}}\npassword_file: {}\n", pw.display()), 0o644);
    write(&h.join("config/connections/sap/BAD.yaml"), "transport: mock\nrfc: {ashost: h, passwd: hunter2-secret}\n", 0o644);
    write(&h.join("config/wfen/connections/sap/PRD.yaml"), "transport: mock\npassword_env: PRVD_TEST_NOT_SET\n", 0o644);
    let all = |o: &Output| out(o) + &err(o);

    let o = run(&["connections", "--home", hs]);
    let t = out(&o);
    assert!(t.contains("PRD") && t.contains("BAD") && t.contains("shared"), "{t}");
    let o = run(&["connections", "check", "sap/PRD", "--home", hs]);
    assert!(o.status.success(), "{}", all(&o));
    assert!(out(&o).contains("secret password by file") && !all(&o).contains("hunter2"), "{}", all(&o));
    // inline: refused by name, the value not repeated
    let o = run(&["connections", "show", "sap/BAD", "--home", hs]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("`rfc.passwd` is a secret written inline") && !all(&o).contains("hunter2"), "{}", all(&o));
    // loose: refused
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&pw, std::fs::Permissions::from_mode(0o644)).unwrap();
        let o = run(&["connections", "check", "sap/PRD", "--home", hs]);
        assert_eq!(o.status.code(), Some(1));
        assert!(out(&o).contains("chmod 600") && !all(&o).contains("hunter2"), "{}", all(&o));
    }
    // the family's own connection is found first (D16)
    let o = run(&["wfen", "connections", "check", "sap/PRD", "--home", hs]);
    assert_eq!(o.status.code(), Some(1));
    assert!(out(&o).contains("(local)") && out(&o).contains("PRVD_TEST_NOT_SET is not set"), "{}", all(&o));
    assert_eq!(run(&["connections", "show", "sap/NONE", "--home", hs]).status.code(), Some(3));
    assert_eq!(run(&["connections", "show", "PRD", "--home", hs]).status.code(), Some(2));
    assert_eq!(run(&["connections"]).status.code(), Some(2), "no installation");
    let t = out(&run(&["connections", "types"]));
    assert!(t.contains("sap") && t.contains("rfc") && t.contains("cloud.client_secret"), "{t}");
    // the installation's parts: the shared drop-in
    let v: serde_json::Value = serde_json::from_slice(&run(&["--output", "json", "show", "sap", "--home", hs]).stdout).unwrap();
    assert_eq!(v["connections"][0]["name"], "BAD");
    assert_eq!(v["scope"], "shared");
}

#[test]
fn help_is_a_subcommand() {
    let o = run(&["help"]);
    assert!(o.status.success());
    assert!(out(&o).contains("aoex prvd — the providers of the fleet"));
    for t in ["forms", "manifest", "points", "connections", "secrets", "protocol", "scope", "versions"] {
        let o = run(&["help", t]);
        assert!(o.status.success() && !out(&o).is_empty(), "{t}");
    }
    assert_eq!(run(&["help", "nope"]).status.code(), Some(2));
    assert_eq!(run(&["list"]).status.code(), Some(2), "nothing to read");
}
