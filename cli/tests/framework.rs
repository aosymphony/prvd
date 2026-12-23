//! THE PROVIDER FRAMEWORK end to end, in scratch installations (never the
//! live estate): `uninstall`, the operation `probe` and `list items` against
//! a stand-in external program (specs/test/cli/fixtures/standin-provider.sh),
//! the settings of external providers, a part's tunables in `show` and
//! `check`, the install-scope columns of `list`, `share connection`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_aoex-prvd");

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../specs/test/cli/fixtures/standin-provider.sh")
}

fn write(p: &Path, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn install_program(to: &Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    std::fs::copy(fixture(), to).unwrap();
    std::fs::set_permissions(to, std::fs::Permissions::from_mode(0o755)).unwrap();
}

struct Estate {
    _d: tempfile::TempDir,
    home: PathBuf,
    data: PathBuf,
}

impl Estate {
    fn run_env(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
        let mut c = Command::new(BIN);
        c.args(args).env("AO_HOME", &self.home).env("AO_DATA", &self.data).env("AO_ACCOUNT", "admin").env("PATH", "/usr/bin:/bin");
        for k in ["AO_OUTPUT", "AO_MODE", "AO_DRY_RUN", "AO_CONNECTIONS_DIR", "AO_FORMER_AS_OF", "AO_PRVD_EXTERNAL_ALLOW", "AO_PRVD_EXTERNAL_CANCEL_GRACE_SECS", "AO_PRVD_SECRETS_DIR", "AO_EDITION", "AO_PRVD_NOTIFY"] {
            c.env_remove(k);
        }
        c.env("AO_PRVD_NOTIFY", "off");
        for (k, v) in env {
            c.env(k, v);
        }
        c.output().unwrap()
    }
    fn run(&self, args: &[&str]) -> Output {
        self.run_env(args, &[])
    }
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

const WFEN_POINTS: &str = "family: wfen\npoints:\n  - {id: wfen.runner, contract: 1, what: runs one step, external: true}\n";
const SNAP_POINTS: &str = "family: snap\npoints:\n  - {id: snap.snapshot, contract: 1, what: snapshots a volume, external: true}\n";
const SHELL: &str = "provider: shell\ntitle: Shell\nvendor: V\nwhat: W\nclass: workload\nsubclass: hpc-batch\nversion: 1.0.0\nstate: live\nlicence: Proprietary\ncontributes:\n  - {point: wfen.runner, name: shell, load: builtin, crate: wfen-lib-runner-shell}\n";

fn acme(points: &[&str], extra: &str) -> String {
    let c: String = points.iter().map(|p| format!("  - {{point: {p}, name: acme, load: external, exec: {{program: bin/acme}}, protocol: 1}}\n")).collect();
    format!("provider: acme\ntitle: Acme\nvendor: Acme Corp\nwhat: a stand-in scheduler\nclass: workload\nsubclass: hpc-batch\nversion: 0.1.0\nstate: partial\nlicence: Proprietary\nrequires: {{protocol: [1]}}\n{extra}contributes:\n{c}")
}

/// An installation: families wfen (a built-in provider `shell`) and snap,
/// and the external provider `acme` as a drop-in of `holder` with the
/// stand-in program.
fn estate(holder: &str, points: &[&str], extra: &str) -> Estate {
    let d = tempfile::tempdir().unwrap();
    let (home, data) = (d.path().join("appl"), d.path().join("data"));
    write(&home.join("wfen/specs/extension-points.yaml"), WFEN_POINTS);
    write(&home.join("snap/specs/extension-points.yaml"), SNAP_POINTS);
    write(&home.join("wfen/specs/providers/shell.yaml"), SHELL);
    write(&home.join(holder).join("providers/acme/provider.yaml"), &acme(points, extra));
    install_program(&home.join(holder).join("providers/acme/bin/acme"));
    std::fs::create_dir_all(&data).unwrap();
    Estate { _d: d, home, data }
}

// tests: uninstall, status, audit
#[test]
fn a_local_provider_is_uninstalled_for_its_family_and_reads_uninstalled() {
    let e = estate("wfen", &["wfen.runner"], "connections: [ssh]\n");
    write(&e.home.join("config/wfen/connections/ssh/batch.yaml"), "host: batch.example.com\n");
    let dropin = e.home.join("wfen/providers/acme");

    // the dry run says it all and removes nothing
    let o = e.run(&["uninstall", "--provider", "acme", "--family", "wfen", "--dry-run", "true"]);
    assert!(o.status.success(), "{}", err(&o));
    let t = out(&o);
    assert!(t.contains("DRY RUN: nothing removed") && t.contains("would remove") && t.contains("bin/acme") && t.contains("acme in wfen: configured → uninstalled"), "{t}");
    assert!(t.contains("kept: 1 connection(s) of type ssh"), "{t}");
    assert!(dropin.join("provider.yaml").is_file() && !e.data.join("state/prvd/audit.jsonl").exists());
    // AO_DRY_RUN latches it too
    let o = e.run_env(&["uninstall", "--provider", "acme", "--family", "wfen"], &[("AO_DRY_RUN", "1")]);
    assert!(o.status.success() && dropin.is_dir(), "{}{}", out(&o), err(&o));

    // the real run
    let o = e.run(&["uninstall", "--provider", "acme", "--family", "wfen", "--output", "json"]);
    assert!(o.status.success(), "{}", err(&o));
    let v = json(&o);
    assert_eq!((v["uninstalled"].as_bool(), v["scope"].as_str(), v["family"].as_str()), (Some(true), Some("local"), Some("wfen")), "{v}");
    assert_eq!(v["removed"].as_array().unwrap().len(), 2);
    assert!(!dropin.exists());
    assert!(e.home.join("config/wfen/connections/ssh/batch.yaml").is_file(), "the connection stays");
    assert!(e.home.join("wfen/specs/providers/shell.yaml").is_file());

    // status reads uninstalled, the audit names who and what
    let o = e.run(&["status", "--provider", "acme", "--output", "json"]);
    let v = json(&o);
    assert_eq!((v["providers"][0]["state"].as_str(), v["providers"][0]["family"].as_str(), v["providers"][0]["by"].as_str()), (Some("uninstalled"), Some("wfen"), Some("admin")), "{v}");
    let o = e.run(&["audit", "--provider", "acme"]);
    let t = out(&o);
    assert!(t.contains("uninstall") && t.contains("configured → uninstalled") && t.contains("connections and instance kept") && t.contains("(admin)"), "{t}");

    // again: nothing to uninstall
    let o = e.run(&["uninstall", "--provider", "acme", "--family", "wfen"]);
    assert_eq!(o.status.code(), Some(3), "{}", err(&o));
    assert!(err(&o).contains("already uninstalled"), "{}", err(&o));
}

// tests: uninstall
#[test]
fn a_built_in_part_and_a_shared_provider_in_use_are_refused_by_name() {
    let e = estate("prvd", &["wfen.runner", "snap.snapshot"], "");
    let o = e.run(&["uninstall", "--provider", "shell"]);
    assert_eq!(o.status.code(), Some(4), "{}", err(&o));
    assert!(err(&o).contains("PRVD3110E") && err(&o).contains("aoex uninstall --family wfen"), "{}", err(&o));
    // shared and used by both hosting families
    let o = e.run(&["uninstall", "--provider", "acme", "--purge", "true"]);
    assert_eq!(o.status.code(), Some(4), "{}", err(&o));
    assert!(err(&o).contains("PRVD3111E") && err(&o).contains("still used by snap, wfen"), "{}", err(&o));
    assert!(e.home.join("prvd/providers/acme/bin/acme").is_file(), "a refusal removes nothing");
    // snap ends its use, wfen gives it up: it goes
    assert!(e.run(&["activate", "--provider", "acme", "--family", "snap"]).status.success());
    assert!(e.run(&["deactivate", "--provider", "acme", "--family", "snap", "--reason", "not used"]).status.success());
    let o = e.run(&["wfen", "uninstall", "--provider", "acme"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(out(&o).contains("provider acme is uninstalled from prvd (shared)"), "{}", out(&o));
    assert!(!e.home.join("prvd/providers/acme").exists());
    let o = e.run(&["uninstall", "--provider", "no-such"]);
    assert_eq!(o.status.code(), Some(3));
}

// tests: probe
#[test]
fn probe_calls_the_operation_probe_of_an_external_contribution() {
    let e = estate("wfen", &["wfen.runner"], "connections: [ssh]\n");
    write(&e.home.join("config/wfen/connections/ssh/batch.yaml"), "host: batch.example.com\n");
    // reachable: the program said what answered, and saw the connection by reference
    let o = e.run(&["probe", "--provider", "acme", "--family", "wfen"]);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    let t = out(&o);
    assert!(t.contains("wfen.runner acme: probe operation: ok — the stand-in scheduler answers (connection ssh/batch)"), "{t}");
    // a built-in contribution has no such operation
    let o = e.run(&["probe", "--provider", "shell", "--family", "wfen"]);
    assert!(out(&o).contains("1 built-in contribution(s): probe operation: not offered"), "{}", out(&o));
    let v = json(&e.run(&["probe", "--provider", "shell", "--family", "wfen", "--output", "json"]));
    assert_eq!((v["probes"][0]["operations"][0]["probe"].as_str(), v["probes"][0]["ok"].as_bool()), (Some("not offered"), Some(true)), "{v}");

    // the system is down: the probe fails, the finding names the contribution, the state turns
    write(&e.home.join("wfen/providers/acme/system-down"), "");
    let o = e.run(&["probe", "--provider", "acme", "--family", "wfen", "--output", "json"]);
    assert_eq!(o.status.code(), Some(1), "{}", err(&o));
    let v = json(&o);
    assert_eq!(v["probes"][0]["operations"][0]["probe"], "failed");
    assert!(v["probes"][0]["findings"][0].as_str().unwrap().contains("wfen.runner acme: probe operation: PRVD0005E the system is not reachable"), "{v}");
    let t = out(&e.run(&["audit", "--provider", "acme"]));
    assert!(t.contains("ready → probe failed"), "{t}");
}

// tests: probe, list items
#[test]
fn the_settings_of_external_providers_are_read() {
    let e = estate("wfen", &["wfen.runner"], "");
    // certified-only: a part without a certified certification is never started
    let o = e.run_env(&["probe", "--provider", "acme", "--family", "wfen"], &[("AO_PRVD_EXTERNAL_ALLOW", "certified-only")]);
    assert_eq!(o.status.code(), Some(1));
    assert!(out(&o).contains("PRVD3130E") && out(&o).contains("certified-only"), "{}", out(&o));
    let o = e.run_env(&["list", "items", "--provider", "acme", "--kind", "jobs"], &[("AO_PRVD_EXTERNAL_ALLOW", "certified-only")]);
    assert_eq!(o.status.code(), Some(4), "{}", err(&o));
    assert!(err(&o).contains("PRVD3130E"), "{}", err(&o));
    // enterprise: by the installation's edition
    let o = e.run_env(&["list", "items", "--provider", "acme", "--kind", "jobs"], &[("AO_PRVD_EXTERNAL_ALLOW", "enterprise"), ("AO_EDITION", "community")]);
    assert_eq!(o.status.code(), Some(4));
    assert!(err(&o).contains("edition is community"), "{}", err(&o));
    let o = e.run_env(&["list", "items", "--provider", "acme", "--kind", "jobs"], &[("AO_PRVD_EXTERNAL_ALLOW", "enterprise"), ("AO_EDITION", "enterprise")]);
    assert!(o.status.success(), "{}", err(&o));
    // a value that is none of the three, a grace that is no number: said, nothing started
    let o = e.run_env(&["list", "items", "--provider", "acme", "--kind", "jobs"], &[("AO_PRVD_EXTERNAL_ALLOW", "nobody")]);
    assert!(!o.status.success() && err(&o).contains("all · enterprise · certified-only"), "{}", err(&o));
    let o = e.run_env(&["list", "items", "--provider", "acme", "--kind", "jobs"], &[("AO_PRVD_EXTERNAL_CANCEL_GRACE_SECS", "soon")]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("prvd.external.cancel-grace-secs"), "{}", err(&o));
    let o = e.run_env(&["list", "items", "--provider", "acme", "--kind", "jobs"], &[("AO_PRVD_EXTERNAL_CANCEL_GRACE_SECS", "5")]);
    assert!(o.status.success(), "{}", err(&o));
}

// tests: list items
#[test]
fn list_items_asks_the_external_program_for_its_objects_of_a_kind() {
    let e = estate("wfen", &["wfen.runner"], "");
    let o = e.run(&["list", "items", "--provider", "acme", "--family", "wfen", "--kind", "jobs", "--connection", "ssh/batch"]);
    assert!(o.status.success(), "{}", err(&o));
    let t = out(&o);
    assert!(t.contains("J-1") && t.contains("nightly-load") && t.contains("running") && t.contains("month-end") && t.contains("2 jobs"), "{t}");
    let v = json(&e.run(&["list", "items", "--provider", "acme", "--kind", "jobs", "--connection", "ssh/batch", "--output", "json"]));
    assert_eq!(v["items"].as_array().unwrap().len(), 2);
    assert_eq!((v["items"][0]["id"].as_str(), v["items"][0]["point"].as_str(), v["items"][0]["item"]["connection"].as_str()), (Some("J-1"), Some("wfen.runner"), Some("ssh/batch")), "{v}");
    // the other order is the same command
    let o = e.run(&["items", "list", "--provider", "acme", "--kind", "snapshots"]);
    assert!(o.status.success() && out(&o).contains("before-upgrade") && out(&o).contains("1 snapshots"), "{}{}", out(&o), err(&o));
    // a kind the program does not offer is said, and is no failure
    let o = e.run(&["list", "items", "--provider", "acme", "--kind", "instances"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(out(&o).contains("0 instances") && out(&o).contains("wfen.runner acme: a list of instances is not offered"), "{}", out(&o));
    // a built-in provider has no external program: its family lists its objects
    let o = e.run(&["list", "items", "--provider", "shell", "--kind", "jobs"]);
    assert_eq!(o.status.code(), Some(3), "{}", err(&o));
    assert!(err(&o).contains("no external contribution"), "{}", err(&o));
    // a kind outside the three is refused by the parser
    let o = e.run(&["list", "items", "--provider", "acme", "--kind", "volumes"]);
    assert_eq!(o.status.code(), Some(2));
    // `list instances` stays the estate's delivery forms
    let o = e.run(&["list", "instances"]);
    assert!(o.status.success() && out(&o).contains("no provider instance is recorded"), "{}", out(&o));
}

// tests: list
#[test]
fn list_says_where_a_part_is_installed_its_owner_and_its_users() {
    let e = estate("prvd", &["wfen.runner", "snap.snapshot"], "added_in: snap\n");
    let v = json(&e.run(&["list", "--output", "json"]));
    let row = |p: &str| v.as_array().unwrap().iter().find(|r| r["provider"] == p).unwrap().clone();
    let (a, s) = (row("acme"), row("shell"));
    assert_eq!((a["installed"].as_str(), a["owner"].as_str(), a["users"].as_str(), a["scope"].as_str()), (Some("shared"), Some("snap"), Some("snap wfen"), Some("shared")), "{a}");
    assert_eq!((s["installed"].as_str(), s["owner"].as_str(), s["users"].as_str()), (Some("family"), Some("wfen"), Some("wfen")), "{s}");
    // a family that deactivated it is no user
    assert!(e.run(&["activate", "--provider", "acme", "--family", "wfen"]).status.success());
    assert!(e.run(&["deactivate", "--provider", "acme", "--family", "wfen"]).status.success());
    let v = json(&e.run(&["list", "--output", "json"]));
    let a = v.as_array().unwrap().iter().find(|r| r["provider"] == "acme").unwrap();
    assert_eq!(a["used_by"], serde_json::json!(["snap"]), "{a}");
    let t = out(&e.run(&["list"]));
    assert!(t.lines().next().unwrap().ends_with("SCOPE   INSTALLED  OWNER  USERS"), "{t}");
}

// tests: share connection, list connections
#[test]
fn a_familys_connection_is_shared_by_a_move() {
    let e = estate("wfen", &["wfen.runner"], "");
    let (local, shared) = (e.home.join("config/wfen/connections/ssh/batch.yaml"), e.home.join("config/connections/ssh/batch.yaml"));
    write(&local, "host: batch.example.com\n");
    let o = e.run(&["share", "connection", "--connection", "ssh/batch", "--family", "wfen", "--dry-run", "true"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(out(&o).contains("DRY RUN: nothing moved") && local.is_file() && !shared.exists(), "{}", out(&o));
    let o = e.run(&["connection", "share", "--connection", "ssh/batch", "--family", "wfen", "--output", "json"]);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(json(&o)["shared"], true);
    assert!(!local.exists() && shared.is_file(), "moved, never copied");
    let v = json(&e.run(&["list", "connections", "--type", "ssh", "--family", "wfen", "--output", "json"]));
    assert_eq!((v[0]["name"].as_str(), v[0]["scope"].as_str()), (Some("batch"), Some("shared")), "{v}");
    assert!(std::fs::read_to_string(e.data.join("state/prvd/instances.jsonl")).unwrap().contains("\"verb\":\"share connection\""));
    // a same-named shared connection refuses a second family's
    write(&e.home.join("config/snap/connections/ssh/batch.yaml"), "host: other.example.com\n");
    let o = e.run(&["share", "connection", "--connection", "ssh/batch", "--family", "snap"]);
    assert_eq!(o.status.code(), Some(4), "{}", err(&o));
    assert!(err(&o).contains("PRVD3120E") && e.home.join("config/snap/connections/ssh/batch.yaml").is_file(), "{}", err(&o));
    // no family, no such connection, no such type
    assert_eq!(e.run(&["share", "connection", "--connection", "ssh/batch"]).status.code(), Some(2));
    assert_eq!(e.run(&["share", "connection", "--connection", "ssh/none", "--family", "wfen"]).status.code(), Some(3));
    assert_eq!(e.run(&["share", "connection", "--connection", "no-such-type/x", "--family", "wfen"]).status.code(), Some(3));
}

// tests: show, check
#[test]
fn a_parts_tunables_are_shown_and_checked_against_its_familys_settings() {
    let e = estate("wfen", &["wfen.runner"], "settings: [wfen.acme.timeout-secs, wfen.acme.no-such]\n");
    write(
        &e.home.join("wfen/specs/configs/settings.yaml"),
        "family: wfen\nsettings:\n  - {key: wfen.acme.timeout-secs, group: runs, scope: estate, store: ao-env, label: Acme call timeout, type: int, default: 60, help: h}\n",
    );
    let v = json(&e.run(&["show", "--provider", "acme", "--output", "json"]));
    let s = v["settings"].as_array().unwrap();
    assert_eq!((s[0]["key"].as_str(), s[0]["declared"].as_bool(), s[0]["default"].as_str(), s[0]["env"].as_str(), s[0]["family"].as_str()), (Some("wfen.acme.timeout-secs"), Some(true), Some("60"), Some("AO_WFEN_ACME_TIMEOUT_SECS"), Some("wfen")), "{v}");
    assert_eq!(s[1]["declared"], false);
    let t = out(&e.run(&["show", "--provider", "acme"]));
    assert!(t.contains("setting wfen.acme.timeout-secs (wfen) — Acme call timeout, default 60 · AO_WFEN_ACME_TIMEOUT_SECS"), "{t}");
    let o = e.run(&["check", "--provider", "acme"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(out(&o).contains("`wfen.acme.no-such` is not a key of family wfen's settings catalogue"), "{}", out(&o));
    assert!(!out(&o).contains("timeout-secs` is not"), "{}", out(&o));
}

// tests: check connection
#[test]
fn a_relative_secret_file_is_read_from_the_secrets_directory() {
    use std::os::unix::fs::PermissionsExt;
    let e = estate("wfen", &["wfen.runner"], "");
    write(&e.home.join("config/connections/vault/main.yaml"), "address: http://127.0.0.1:1\nauth: token\ntoken_file: vault/main.token\n");
    let o = e.run(&["show", "connection", "--connection", "vault/main", "--output", "json"]);
    assert!(o.status.success(), "{}", err(&o));
    let beside = e.home.join("config/connections/vault/vault/main.token");
    assert_eq!(json(&o)["secrets"][0]["target"].as_str(), beside.to_str(), "not found anywhere: beside the connection is named");
    // in $AO_HOME/secrets (prvd.secrets.dir empty)
    let dflt = e.home.join("secrets/vault/main.token");
    write(&dflt, "t\n");
    std::fs::set_permissions(&dflt, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(json(&e.run(&["show", "connection", "--connection", "vault/main", "--output", "json"]))["secrets"][0]["target"].as_str(), dflt.to_str());
    // in the directory the setting names
    let set = e.home.join("vaulted/vault/main.token");
    write(&set, "t\n");
    std::fs::set_permissions(&set, std::fs::Permissions::from_mode(0o600)).unwrap();
    let o = e.run_env(&["show", "connection", "--connection", "vault/main", "--output", "json"], &[("AO_PRVD_SECRETS_DIR", e.home.join("vaulted").to_str().unwrap())]);
    assert_eq!(json(&o)["secrets"][0]["target"].as_str(), set.to_str(), "{}", err(&o));
}
