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

/// A scratch AO_DATA for every call (one per test process): a binary run
/// without one writes to the live default /dat/ao.
fn scratch_data() -> &'static std::path::Path {
    static D: std::sync::OnceLock<tempfile::TempDir> = std::sync::OnceLock::new();
    D.get_or_init(|| tempfile::tempdir().unwrap()).path()
}

fn run(args: &[&str]) -> Output {
    Command::new(BIN).args(args).env("AO_DATA", scratch_data()).env("AO_FORMER_AS_OF", "1.1.70").env_remove("AO_HOME").env_remove("AO_OUTPUT").env_remove("AO_MODE").env_remove("AO_CONNECTIONS_DIR").output().unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

const POINTS: &str = "family: wfen\npoints:\n  - {id: wfen.runner, contract: 1, what: runs one step, external: false}\n";
const SLURM: &str = "provider: slurm\ntitle: Slurm\nvendor: SchedMD\nwhat: HPC\nclass: workload\nsubclass: hpc-batch\nversion: 1.0.0\nstate: live\nlicence: Proprietary\ncontributes:\n  - {point: wfen.runner, name: slurm, load: builtin, crate: wfen-lib-runner-slurm}\n";
const SAP: &str = "provider: sap\ntitle: SAP\nvendor: SAP SE\nwhat: XBP\nclass: erp\nversion: 1.0.0\nstate: partial\nlicence: Proprietary\nconnections: [sap]\nrequires: {protocol: [1]}\ncertification: [{by: SAP ICC, version: 1.0.0, status: planned}]\ncontributes:\n  - {point: wfen.runner, name: sap, load: external, exec: {program: aoex-sapi, args: [prvd]}}\n";

fn fleet(root: &Path) {
    write(&root.join("wfen/Cargo.toml"), "", 0o644);
    write(&root.join("wfen/specs/extension-points.yaml"), POINTS, 0o644);
    write(&root.join("wfen/specs/providers/slurm.yaml"), SLURM, 0o644);
    write(&root.join("sapi/Cargo.toml"), "", 0o644);
    write(&root.join("sapi/specs/providers/sap.yaml"), SAP, 0o644);
}

/// THE FORMER FORMS (one release): the positional provider — in the
/// family-first form too — and a bare boolean run with a warning naming the
/// new form; from the release the table names they are refused.
// tests: show, check, points
#[test]
fn the_former_forms_run_with_a_warning_until_their_release() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path().to_str().unwrap();
    fleet(d.path());
    let until = "(the old one is refused from v1.1.71)";
    let o = run(&["show", "slurm", "--fleet-root", r]); // former-form: keep
    assert!(o.status.success() && out(&o).contains("Slurm"), "{}", err(&o));
    assert!(err(&o).contains(&format!("warning: aoex prvd show <provider> is an old form — write aoex prvd show --provider <provider> {until}")), "{}", err(&o)); // former-form: keep
    let o = run(&["wfen", "show", "slurm", "--fleet-root", r]); // former-form: keep
    assert!(o.status.success() && out(&o).contains("Slurm"), "{}", err(&o));
    assert!(err(&o).contains("write aoex prvd show --provider <provider>"), "{}", err(&o));
    let o = run(&["points", "--exits", "--fleet-root", r]); // former-form: keep
    assert!(err(&o).contains(&format!("warning: --exits without a value is an old form — write --exits true {until}")), "{}", err(&o));
    // the new form: silent
    let o = run(&["show", "--provider", "slurm", "--fleet-root", r]);
    assert!(o.status.success() && !err(&o).contains("old form"), "{}", err(&o));
    // from the release the table names: refused
    let at = |a: &[&str]| Command::new(BIN).args(a).env("AO_DATA", scratch_data()).env("AO_FORMER_AS_OF", "1.1.71").env_remove("AO_HOME").env_remove("AO_OUTPUT").env_remove("AO_MODE").output().unwrap();
    let o = at(&["show", "slurm", "--fleet-root", r]); // former-form: keep
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
    assert!(err(&o).contains("is an old form, refused since v1.1.71 — write aoex prvd show --provider <provider>") && out(&o).is_empty(), "{}", err(&o));
}

#[test]
fn list_show_points_over_a_checkout() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path().to_str().unwrap();
    fleet(d.path());
    let o = run(&["list", "--fleet-root", r]);
    assert!(o.status.success(), "{}", err(&o));
    let t = out(&o);
    assert!(t.contains("slurm") && t.contains("sap") && t.contains("2 contribution(s)"), "{t}");
    let o = run(&["--output", "json", "list", "--fleet-root", r, "--state", "partial"]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v.as_array().unwrap().len(), 1);
    assert_eq!(v[0]["provider"], "sap");
    assert_eq!(v[0]["scope"], "shared");
    let o = run(&["show", "--provider", "sap", "--fleet-root", r]);
    let t = out(&o);
    assert!(t.contains("sap — SAP (SAP SE)") && t.contains("certification: SAP ICC"), "{t}");
    assert!(t.contains("class erp (ERP)"), "{t}");
    let o = run(&["--output", "json", "show", "--provider", "slurm", "--fleet-root", r]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!((v["class"].as_str(), v["class_title"].as_str()), (Some("workload"), Some("Workload systems")));
    // the class: a column of the list, and its filter
    let t = out(&run(&["list", "--fleet-root", r]));
    assert!(t.starts_with("PROVIDER  CLASS"), "{t}");
    assert!(t.find("slurm").unwrap() < t.find("sap ").unwrap(), "rows in the classes' order (workload before erp): {t}");
    let o = run(&["--output", "json", "list", "--fleet-root", r, "--class", "workload"]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v.as_array().unwrap().len(), 1);
    assert_eq!((v[0]["provider"].as_str(), v[0]["class"].as_str()), (Some("slurm"), Some("workload")));
    assert!(out(&run(&["list", "--fleet-root", r, "--class", "database"])).contains("0 contribution(s)"));
    let o = run(&["list", "--fleet-root", r, "--class", "db"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("not a provider class") && err(&o).contains("database"), "{}", err(&o));
    let t = out(&run(&["help", "classes"]));
    assert!(t.contains("workload") && t.contains("Workload systems"), "{t}");
    assert!(t.contains("› object") && t.contains("› hpc-batch") && !t.contains("object-storage"), "the subclasses: {t}");
    // the subclass: a column of the list, and its filter under --class
    let o = run(&["--output", "json", "list", "--fleet-root", r, "--class", "workload", "--subclass", "hpc-batch"]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!((v[0]["provider"].as_str(), v[0]["subclass"].as_str()), (Some("slurm"), Some("hpc-batch")));
    assert!(out(&run(&["list", "--fleet-root", r, "--class", "workload", "--subclass", "hosts"])).contains("0 contribution(s)"));
    for (args, want) in [
        (["--class", "workload", "--subclass", "object"], "not a subclass of `workload`"),
        (["--class", "erp", "--subclass", "object"], "class `erp` has no subclasses"),
    ] {
        let o = run(&[&["list", "--fleet-root", r][..], &args[..]].concat());
        assert_eq!(o.status.code(), Some(2));
        assert!(err(&o).contains(want), "{}", err(&o));
    }
    let o = run(&["list", "--fleet-root", r, "--subclass", "hosts"]);
    assert_eq!(o.status.code(), Some(2), "--subclass needs --class");
    let t = out(&run(&["show", "--provider", "slurm", "--fleet-root", r]));
    assert!(t.contains("class workload (Workload systems) › hpc-batch (HPC and batch schedulers)"), "{t}");
    let o = run(&["show", "--provider", "veeam", "--fleet-root", r]);
    assert_eq!(o.status.code(), Some(3));
    let o = run(&["points", "--fleet-root", r]);
    assert!(out(&o).contains("wfen.runner"), "{}", out(&o));
}

#[test]
fn the_products_licence_is_shown_and_not_recorded_is_said() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path().to_str().unwrap();
    fleet(d.path());
    let o = run(&["show", "--provider", "sap", "--fleet-root", r]);
    assert!(out(&o).contains("the product's licence: not recorded"), "{}", out(&o));
    write(&d.path().join("sapi/specs/providers/sap.yaml"), &format!("{SAP}product_licence: {{product: sap-s4hana, kinds: [subscription], evaluation: {{possible: true}}, source: 'https://vendor.example.org/terms'}}\n"), 0o644);
    let t = out(&run(&["show", "--provider", "sap", "--fleet-root", r]));
    assert!(t.contains("the product's licence: subscription · evaluation possible: length not recorded · https://vendor.example.org/terms"), "{t}");
    let o = run(&["--output", "json", "status", "--fleet-root", r]);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let row = |p: &str| v["providers"].as_array().unwrap().iter().find(|x| x["provider"] == p).unwrap().clone();
    assert_eq!((row("sap")["product_licence"]["product"].as_str(), row("sap")["connected"].as_bool()), (Some("sap-s4hana"), Some(false)));
    assert!(row("slurm")["product_licence"].is_null() && row("slurm")["connected"].is_null(), "it names no connection: nobody can tell");
}

#[test]
fn both_command_forms_are_one_command() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path().to_str().unwrap();
    fleet(d.path());
    let a = out(&run(&["wfen", "list", "--fleet-root", r]));
    let b = out(&run(&["--package", "wfen", "list", "--fleet-root", r]));
    let c = out(&run(&["wfen", "--fleet-root", r]));
    assert_eq!(a, b);
    assert_eq!(a, c);
    // the wfen view: its own part, and sap's contribution to wfen.runner
    assert!(a.contains("slurm") && a.contains("sap"), "{a}");
    let s = out(&run(&["sapi", "list", "--fleet-root", r]));
    assert!(s.contains("sap") && !s.contains("slurm"), "{s}");
    let o = run(&["nosuch", "list", "--fleet-root", r]);
    assert_eq!(o.status.code(), Some(3), "{}", err(&o));
    assert!(err(&o).contains("no family `nosuch`"));
}

#[test]
fn check_fails_on_an_error_and_names_it() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path().to_str().unwrap();
    fleet(d.path());
    let o = run(&["check", "--fleet-root", r]);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    // the external part on a host without an adapter: a warning; --strict fails it
    assert!(out(&o).contains("no external adapter"), "{}", out(&o));
    assert_eq!(run(&["check", "--strict", "true", "--fleet-root", r]).status.code(), Some(1));
    write(&d.path().join("wfen/specs/providers/bad.yaml"), "provider: Bad\nversion: '1.0'\nstate: live\nlicence: MIT\ncontributes:\n  - {point: wfen.nope, name: x, load: builtin}\n", 0o644);
    let o = run(&["check", "--fleet-root", r]);
    assert_eq!(o.status.code(), Some(1));
    let t = out(&o);
    for want in ["not a lowercase kebab id", "not a semantic version", "needs `crate:`", "named `bad.yaml`", "`class` is required"] {
        assert!(t.contains(want), "{want}: {t}");
    }
    // a family named like a verb
    std::fs::create_dir_all(d.path().join("points/specs")).unwrap();
    let t = out(&run(&["check", "--provider", "slurm", "--fleet-root", r]));
    assert!(!t.contains("bad.yaml"), "filtered to slurm: {t}");
    let t = out(&run(&["check", "--fleet-root", r]));
    assert!(t.contains("equals a prvd verb"), "{t}");
}

#[test]
fn the_catalogue_is_generated_and_checked() {
    let d = tempfile::tempdir().unwrap();
    let r = d.path().to_str().unwrap();
    fleet(d.path());
    let f = d.path().join("providers.yaml");
    let fs = f.to_str().unwrap();
    assert!(run(&["catalogue", "--fleet-root", r, "--out", fs]).status.success());
    let text = std::fs::read_to_string(&f).unwrap();
    assert!(text.starts_with("# THE FLEET'S PROVIDER CATALOGUE — GENERATED"), "{text}");
    assert!(text.contains("sapi/specs/providers/sap.yaml"), "paths are relative: {text}");
    assert!(run(&["catalogue", "--fleet-root", r, "--out", fs, "--check", "true"]).status.success());
    write(&d.path().join("wfen/specs/providers/slurm.yaml"), &SLURM.replace("1.0.0", "1.1.0"), 0o644);
    let o = run(&["catalogue", "--fleet-root", r, "--out", fs, "--check", "true"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("is stale"), "{}", err(&o));
    assert_eq!(run(&["catalogue", "--out", fs]).status.code(), Some(2), "needs --fleet-root");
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
    assert_eq!(out(&run(&["list", "connections", "--home", hs])), t, "list connections");
    // the other order is the same command
    assert!(run(&["connections", "check", "--connection", "sap/PRD", "--home", hs]).status.success());
    let o = run(&["check", "connection", "--connection", "sap/PRD", "--home", hs]);
    assert!(o.status.success(), "{}", all(&o));
    assert!(out(&o).contains("secret password by file") && !all(&o).contains("hunter2"), "{}", all(&o));
    // inline: refused by name, the value not repeated
    let o = run(&["show", "connection", "--connection", "sap/BAD", "--home", hs]);
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o).contains("`rfc.passwd` is a secret written inline") && !all(&o).contains("hunter2"), "{}", all(&o));
    // loose: refused
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&pw, std::fs::Permissions::from_mode(0o644)).unwrap();
        let o = run(&["check", "connection", "--connection", "sap/PRD", "--home", hs]);
        assert_eq!(o.status.code(), Some(1));
        assert!(out(&o).contains("chmod 600") && !all(&o).contains("hunter2"), "{}", all(&o));
    }
    // the family's own connection is found first (D16)
    let o = run(&["wfen", "check", "connection", "--connection", "sap/PRD", "--home", hs]);
    assert_eq!(o.status.code(), Some(1));
    assert!(out(&o).contains("(local)") && out(&o).contains("PRVD_TEST_NOT_SET is not set"), "{}", all(&o));
    assert_eq!(run(&["show", "connection", "--connection", "sap/NONE", "--home", hs]).status.code(), Some(3));
    assert_eq!(run(&["show", "connection", "--connection", "PRD", "--home", hs]).status.code(), Some(2));
    assert_eq!(run(&["connections"]).status.code(), Some(2), "no installation");
    let t = out(&run(&["connections", "types"]));
    assert!(t.contains("sap") && t.contains("rfc") && t.contains("cloud.client_secret"), "{t}");
    // the installation's parts: the shared drop-in
    let v: serde_json::Value = serde_json::from_slice(&run(&["--output", "json", "show", "--provider", "sap", "--home", hs]).stdout).unwrap();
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

#[test]
fn secret_references_check_and_read() {
    let d = tempfile::tempdir().unwrap();
    let h = d.path();
    let pw = h.join("secrets/db");
    write(&pw, "file-secret-1\n", 0o600);
    let loose = h.join("secrets/loose");
    write(&loose, "x\n", 0o644);
    let home = h.to_str().unwrap();
    let file_ref = format!("file:{}", pw.display());
    // read goes to a pipe: the value, no newline
    let o = run(&["--home", home, "read", "secret", "--secret", &file_ref]);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(out(&o), "file-secret-1");
    // check never prints the value
    let o = run(&["--home", home, "check", "secret", "--secret", &file_ref]);
    assert!(o.status.success() && out(&o).contains("ok") && !out(&o).contains("file-secret-1"), "{}", out(&o));
    let o = run(&["--home", home, "check", "secret", "--secret", &format!("file:{}", loose.display())]);
    assert!(!o.status.success() && err(&o).contains("chmod 600"), "{}", err(&o));
    let o = Command::new(BIN).args(["read", "secret", "--secret", "env:WP3_T_SECRET"]).env("AO_DATA", scratch_data()).env("WP3_T_SECRET", "env-secret-2").env_remove("AO_HOME").output().unwrap();
    assert_eq!(out(&o), "env-secret-2");
    let o = run(&["check", "secret", "--secret", "env:WP3_T_UNSET_XYZ"]);
    assert!(!o.status.success() && err(&o).contains("WP3_T_UNSET_XYZ is not set"), "{}", err(&o));
    let o = run(&["check", "secret", "--secret", "password123"]);
    assert_eq!(o.status.code(), Some(2), "{}", err(&o));
    // a vault reference without a connection: not found, nothing printed
    let o = run(&["--home", home, "check", "secret", "--secret", "vault:nope/app#pw"]);
    assert_eq!(o.status.code(), Some(3), "{}", err(&o));
}

/// Against a live Vault (KV v2) when AO_TEST_VAULT_ADDR and
/// AO_TEST_VAULT_TOKEN are given — the WP3 proof runs it against a dev
/// server in podman, which holds `secret/app/db` with `password`.
#[test]
fn vault_kv_v2_live_when_given() {
    let (Ok(addr), Ok(token)) = (std::env::var("AO_TEST_VAULT_ADDR"), std::env::var("AO_TEST_VAULT_TOKEN")) else {
        eprintln!("skipped: AO_TEST_VAULT_ADDR / AO_TEST_VAULT_TOKEN not set");
        return;
    };
    let d = tempfile::tempdir().unwrap();
    let h = d.path();
    write(&h.join("config/connections/vault/dev.yaml"), &format!("address: {addr}\nkv_mount: secret\nauth: token\ntoken_env: WP3_T_VAULT_TOKEN\n"), 0o644);
    let call = |args: &[&str], tok: &str| Command::new(BIN).args(args).env("AO_HOME", h).env("AO_DATA", scratch_data()).env("WP3_T_VAULT_TOKEN", tok).env_remove("AO_CONNECTIONS_DIR").output().unwrap();
    let o = call(&["read", "secret", "--secret", "vault:dev/app/db#password"], &token);
    assert!(o.status.success(), "{}", err(&o));
    assert!(!out(&o).is_empty());
    let value = out(&o);
    let o = call(&["check", "connection", "--connection", "vault/dev"], &token);
    assert!(o.status.success() && !out(&o).contains(&value) && !out(&o).contains(&token), "{}", out(&o));
    let o = call(&["check", "secret", "--secret", "vault:dev/app/db#password"], "wrong-token");
    assert!(!o.status.success() && err(&o).contains("http 403") && !err(&o).contains("wrong-token"), "{}", err(&o));
}
