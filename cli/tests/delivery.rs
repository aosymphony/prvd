//! THE DELIVERY end to end (provider-concept §2.1f): the instance commands
//! over a scratch installation — `list instances`, `show instance`, `set
//! instance`, `provision` and `deprovision` (sdlc is a stand-in script that
//! records its call and answers as sdlc does: no engine is touched),
//! `connect` (a connection of the type written, the secret by reference),
//! and the dry run's latch. Never the live estate.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_aoex-prvd");

fn write(p: &Path, text: &str, mode: u32) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).unwrap();
}

struct Estate {
    _dir: tempfile::TempDir,
    home: PathBuf,
    data: PathBuf,
    sdlc: PathBuf,
    calls: PathBuf,
}

const PG: &str = "provider: postgresql\ntitle: PostgreSQL\nvendor: PGDG\nwhat: a database\nclass: database\nsubclass: relational\nversion: 0.1.0\nstate: partial\nlicence: Proprietary\ndelivery:\n  container: {recipe: specs/provision/postgresql.container.yaml}\n  external: {}\ncontributes:\n  - {point: migr.target, name: postgresql, load: builtin, crate: migr-db}\n";
const PG_RECIPE: &str = "recipe: postgresql\nform: container\nimage: \"docker.io/library/postgres:{tag}\"\nports: [\"127.0.0.1:{port}:5432/tcp\"]\nsettings:\n  tag: {default: 16.10-alpine, what: the image tag}\n  port: {default: 5433, what: the host port}\nhealth: {kind: tcp, port: \"{port}\"}\nendpoint: \"postgresql://127.0.0.1:{port}\"\n";
const KC: &str = "provider: keycloak\ntitle: Keycloak\nvendor: CNCF\nwhat: an identity server\nclass: identity\nversion: 0.1.0\nstate: partial\nlicence: Proprietary\nconnections: [keycloak]\ncontributes:\n  - {point: migr.target, name: keycloak, load: builtin, crate: migr-db}\n";

/// The stand-in sdlc: its arguments recorded, sdlc's answer printed.
const SDLC: &str = r#"#!/bin/sh
printf '%s\n' "$*" >> "$SDLC_CALLS"
case "$*" in
  *"provider install"*"--dry-run true"*) echo '{"dry_run":true,"started":false,"calls":["aoex vcft run container --target podman:///user/ao-postgresql --image docker.io/library/postgres:16.10-alpine"],"exit":0}' ;;
  *"provider install"*) if [ -n "$SDLC_UNHEALTHY" ]; then echo '{"started":true,"target":"podman:///user/ao-postgresql","endpoint":"postgresql://127.0.0.1:5433","health":{"status":"failed","detail":"127.0.0.1:5433 does not answer"},"exit":1}'; exit 1; fi
     echo '{"started":true,"target":"podman:///user/ao-postgresql","endpoint":"postgresql://127.0.0.1:5433","health":{"status":"ok","detail":"127.0.0.1:5433 accepts connections"},"exit":0}' ;;
  *"provider uninstall"*"--dry-run true"*) echo '{"dry_run":true,"removed":false,"calls":["aoex vcft delete container --target podman:///user/ao-postgresql --force"],"exit":0}' ;;
  *"provider uninstall"*) echo '{"removed":true,"left":[],"exit":0}' ;;
  *"provider status"*) echo '{"providers":[{"provider":"postgresql","health":{"status":"ok","detail":"it answers"}}],"exit":0}' ;;
  *) echo '{"error":"unexpected call"}'; exit 2 ;;
esac
"#;

fn estate() -> Estate {
    let d = tempfile::tempdir().unwrap();
    let home = d.path().join("home");
    let data = d.path().join("data");
    write(&home.join("migr/specs/extension-points.yaml"), "family: migr\npoints:\n  - {id: migr.target, contract: 1, what: a migration target, external: false}\n", 0o644);
    write(&home.join("migr/specs/providers/postgresql.yaml"), PG, 0o644);
    write(&home.join("migr/specs/providers/keycloak.yaml"), KC, 0o644);
    write(&home.join("migr/specs/provision/postgresql.container.yaml"), PG_RECIPE, 0o644);
    let sdlc = d.path().join("sdlc-stand-in.sh");
    write(&sdlc, SDLC, 0o755);
    let calls = d.path().join("sdlc.calls");
    Estate { home, data, sdlc, calls, _dir: d }
}

impl Estate {
    fn cmd(&self, args: &[&str]) -> Command {
        let mut c = Command::new(BIN);
        c.arg("--home").arg(&self.home).args(args).env("AO_DATA", &self.data).env("AO_PRVD_SDLC", &self.sdlc).env("SDLC_CALLS", &self.calls).env("USER", "op1");
        for v in ["AO_HOME", "AO_OUTPUT", "AO_MODE", "AO_CONNECTIONS_DIR", "AO_DRY_RUN", "AO_WF_STEP", "AO_ACCOUNT", "AO_USER", "SDLC_UNHEALTHY"] {
            c.env_remove(v);
        }
        c
    }
    fn run(&self, args: &[&str]) -> Output {
        self.cmd(args).output().unwrap()
    }
    fn json(&self, args: &[&str]) -> serde_json::Value {
        let mut a = vec!["--output", "json"];
        a.extend(args);
        let o = self.run(&a);
        assert!(o.status.success(), "{args:?}: {}", err(&o));
        serde_json::from_slice(&o.stdout).unwrap_or_else(|e| panic!("{args:?}: {e}: {}", out(&o)))
    }
    fn calls(&self) -> String {
        std::fs::read_to_string(&self.calls).unwrap_or_default()
    }
    fn instance(&self, p: &str) -> PathBuf {
        self.home.join("config/providers").join(p).join("instance.yaml")
    }
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

// tests: check
#[test]
fn check_refuses_a_part_whose_recipe_is_missing() {
    let e = estate();
    let o = e.run(&["check"]);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    std::fs::remove_file(e.home.join("migr/specs/provision/postgresql.container.yaml")).unwrap();
    let o = e.run(&["check"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(out(&o).contains("delivery.container: the recipe `specs/provision/postgresql.container.yaml` is not a file of family migr"), "{}", out(&o));
}

// tests: list instances, show instance
#[test]
fn every_provider_is_external_until_an_instance_says_otherwise() {
    let e = estate();
    let o = e.run(&["list", "instances"]);
    assert!(o.status.success() && out(&o).contains("no provider instance is recorded"), "{}", out(&o));
    let v = e.json(&["list", "instances", "--all"]);
    let rows = v["instances"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    let pg = rows.iter().find(|r| r["provider"] == "postgresql").unwrap();
    assert_eq!((&pg["set"], &pg["form"], &pg["offered"]), (&serde_json::json!(false), &serde_json::json!("external"), &serde_json::json!(["container", "external"])));
    assert_eq!(pg["recipes"]["container"][0], serde_json::json!({"family": "migr", "recipe": "specs/provision/postgresql.container.yaml"}));
    let kc = rows.iter().find(|r| r["provider"] == "keycloak").unwrap();
    assert_eq!(kc["offered"], serde_json::json!(["external"]));
    let o = e.run(&["show", "instance", "postgresql"]);
    assert!(out(&o).contains("can be provided as  container · external") && out(&o).contains("external (the default"), "{}", out(&o));
    assert_eq!(e.run(&["show", "instance", "nope"]).status.code(), Some(3));
    // the other order is the same command
    let o = e.run(&["instances", "list", "--all"]);
    assert!(o.status.success() && out(&o).contains("postgresql"), "{}{}", out(&o), err(&o));
}

// tests: set instance, show instance, list instances
#[test]
fn set_instance_records_the_form_and_refuses_one_not_offered() {
    let e = estate();
    // keycloak offers external only
    let o = e.run(&["set", "instance", "keycloak", "--form", "container", "--platform", "podman:///user"]);
    assert_eq!(o.status.code(), Some(4), "{}", err(&o));
    assert!(err(&o).contains("not offered as container — its parts offer external"), "{}", err(&o));
    // a container needs its platform; an external system its endpoint
    let o = e.run(&["set", "instance", "postgresql", "--form", "container"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("`platform` is required"), "{}", err(&o));
    let o = e.run(&["set", "instance", "postgresql", "--form", "external"]);
    assert!(err(&o).contains("`endpoint` or `connection` is required"), "{}", err(&o));
    let o = e.run(&["set", "instance", "postgresql", "--form", "external", "--endpoint", "db1:5432", "--credentials", "hunter2"]);
    assert!(o.status.code() == Some(2) && err(&o).contains("never the secret") && !e.instance("postgresql").exists(), "{}", err(&o));
    // recorded: the estate's file, the audit line
    let o = e.run(&["set", "instance", "postgresql", "--form", "container", "--platform", "podman:///user", "--target", "podman:///user/pg1", "--endpoint", "127.0.0.1:5432"]);
    assert!(o.status.success() && out(&o).contains("external (default) → container"), "{}{}", out(&o), err(&o));
    let text = std::fs::read_to_string(e.instance("postgresql")).unwrap();
    assert!(text.contains("form: container") && text.contains("platform: podman:///user") && text.contains("by: op1"), "{text}");
    let v = e.json(&["show", "instance", "postgresql"]);
    assert_eq!((&v["form"], &v["set"], &v["scope"], &v["target"]), (&serde_json::json!("container"), &serde_json::json!(true), &serde_json::json!("estate"), &serde_json::json!("podman:///user/pg1")));
    // one family's own instance wins for it
    let o = e.run(&["--family", "migr", "set", "instance", "postgresql", "--form", "external", "--endpoint", "db1.example.com:5432", "--credentials", "env:PG_PW", "--scope", "family"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(e.home.join("config/migr/providers/postgresql/instance.yaml").is_file());
    assert_eq!(e.json(&["--family", "migr", "show", "instance", "postgresql"])["form"], "external");
    assert_eq!(e.json(&["show", "instance", "postgresql"])["form"], "container");
    assert_eq!(e.json(&["list", "instances"])["instances"].as_array().unwrap().len(), 2);
    let o = e.run(&["set", "instance", "postgresql", "--form", "external", "--endpoint", "x:1", "--scope", "family"]);
    assert!(o.status.code() == Some(2) && err(&o).contains("which family's instance"), "{}", err(&o));
    let audit = std::fs::read_to_string(e.data.join("state/prvd/instances.jsonl")).unwrap();
    assert_eq!(audit.lines().count(), 2, "{audit}");
}

// tests: provision, deprovision, show instance
#[test]
fn provision_hands_the_recipe_to_sdlc_and_records_the_instance() {
    let e = estate();
    // not offered that way; no such provider; a platform is a must
    let o = e.run(&["provision", "keycloak", "--form", "container", "--platform", "podman:///user"]);
    assert!(o.status.code() == Some(4) && err(&o).contains("not offered as a container"), "{}", err(&o));
    let o = e.run(&["provision", "postgresql", "--form", "vm", "--platform", "libvirt:///session"]);
    assert!(o.status.code() == Some(4) && err(&o).contains("not offered as a vm — its parts offer container · external"), "{}", err(&o));
    assert_eq!(e.run(&["provision", "nope", "--form", "container", "--platform", "podman:///user"]).status.code(), Some(3));
    assert_eq!(e.run(&["provision", "postgresql", "--form", "container"]).status.code(), Some(2));
    assert_eq!(e.run(&["provision", "postgresql", "--form", "external", "--platform", "x"]).status.code(), Some(2));
    let o = e.run(&["provision", "postgresql", "--form", "container", "--platform", "podman:///user", "--secret", "password=hunter2"]);
    assert!(o.status.code() == Some(2) && err(&o).contains("never the secret") && !err(&o).contains("hunter2"), "{}", err(&o));
    assert!(e.calls().is_empty(), "nothing reached sdlc: {}", e.calls());

    // the dry run: sdlc's own dry run asked, nothing recorded
    let o = e.run(&["provision", "postgresql", "--form", "container", "--platform", "podman:///user", "--dry-run"]);
    assert!(o.status.success() && out(&o).contains("DRY RUN") && out(&o).contains("would run: aoex vcft run container"), "{}{}", out(&o), err(&o));
    assert!(!e.instance("postgresql").exists());

    // the real run
    let o = e.run(&["provision", "postgresql", "--form", "container", "--platform", "podman:///user", "--set", "port=5544"]);
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    assert!(out(&o).contains("provided as a container — podman:///user/ao-postgresql") && out(&o).contains("health ok"), "{}", out(&o));
    let recipe = e.home.join("migr/specs/provision/postgresql.container.yaml");
    let last = e.calls().lines().last().unwrap().to_string();
    assert_eq!(last, format!("provider install postgresql --family migr --recipe {} --form container --platform podman:///user --name ao-postgresql --set port=5544 --json", recipe.display()));
    let v = e.json(&["show", "instance", "postgresql"]);
    assert_eq!(v["form"], "container");
    assert_eq!(v["platform"], "podman:///user");
    assert_eq!(v["target"], "podman:///user/ao-postgresql");
    assert_eq!(v["recipe_family"], "migr");
    assert_eq!(v["recipe"], "specs/provision/postgresql.container.yaml");
    assert_eq!(v["endpoint"], "postgresql://127.0.0.1:5433");
    assert_eq!(v["health"]["status"], "ok");
    assert_eq!(v["provisioned"]["by"], "op1");
    // probed through sdlc's record
    let o = e.run(&["show", "instance", "postgresql", "--probe"]);
    assert!(o.status.success() && out(&o).contains("probe now           ok — it answers"), "{}{}", out(&o), err(&o));
    assert!(e.calls().lines().last().unwrap().starts_with("provider status postgresql --verify"));

    // provided once: a second provision and a connect are refused
    let o = e.run(&["provision", "postgresql", "--form", "container", "--platform", "podman:///user"]);
    assert!(o.status.code() == Some(4) && err(&o).contains("already provided as a container"), "{}", err(&o));
    let o = e.run(&["connect", "postgresql", "--endpoint", "db1:5432"]);
    assert!(o.status.code() == Some(4) && err(&o).contains("AO runs it as a container"), "{}", err(&o));

    // deprovision: dry, then real — the instance goes, the provider is external again
    let o = e.run(&["deprovision", "postgresql", "--dry-run"]);
    assert!(o.status.success() && out(&o).contains("would run: aoex vcft delete container") && e.instance("postgresql").exists(), "{}", out(&o));
    let o = e.run(&["deprovision", "postgresql", "--purge"]);
    assert!(o.status.success() && out(&o).contains("it is external again"), "{}{}", out(&o), err(&o));
    assert_eq!(e.calls().lines().last().unwrap(), "provider uninstall postgresql --json --purge true");
    assert!(!e.instance("postgresql").exists());
    assert_eq!(e.run(&["deprovision", "postgresql"]).status.code(), Some(3));
    let audit = std::fs::read_to_string(e.data.join("state/prvd/instances.jsonl")).unwrap();
    assert!(audit.contains("\"verb\":\"provision\"") && audit.contains("\"verb\":\"deprovision\""), "{audit}");
}

// tests: provision
#[test]
fn a_provision_that_is_not_healthy_is_recorded_and_fails() {
    let e = estate();
    let o = e.cmd(&["provision", "postgresql", "--form", "container", "--platform", "podman:///user"]).env("SDLC_UNHEALTHY", "1").output().unwrap();
    assert_eq!(o.status.code(), Some(1), "{}{}", out(&o), err(&o));
    assert!(err(&o).contains("its health check failed"), "{}", err(&o));
    let v = e.json(&["show", "instance", "postgresql"]);
    assert_eq!((&v["form"], &v["health"]["status"]), (&serde_json::json!("container"), &serde_json::json!("failed")));
}

// tests: connect, show instance, check connection
#[test]
fn connect_writes_the_connection_by_reference_and_records_external() {
    let e = estate();
    // an endpoint that answers: a listener of this test
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let ep = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
    // a secret is refused, and never echoed
    let o = e.run(&["connect", "keycloak", "--endpoint", &ep, "--credentials", "hunter2"]);
    assert!(o.status.code() == Some(2) && err(&o).contains("never the secret") && !err(&o).contains("hunter2"), "{}", err(&o));
    let o = e.run(&["connect", "keycloak", "--endpoint", "not an endpoint"]);
    assert_eq!(o.status.code(), Some(2));
    let o = e.run(&["connect", "keycloak", "--endpoint", &ep, "--credentials", "env:KC_TEST_SECRET", "--field", "client_secret=inline"]);
    assert!(o.status.code() == Some(2) && err(&o).contains("a secret is never written into a connection"), "{}", err(&o));
    let conn = e.home.join("config/connections/keycloak/main.yaml");
    // dry: said, not written
    let o = e.run(&["connect", "keycloak", "--endpoint", &ep, "--credentials", "env:KC_TEST_SECRET", "--field", "realm=ao", "--dry-run"]);
    assert!(o.status.success() && out(&o).contains("DRY RUN") && !conn.exists() && !e.instance("keycloak").exists(), "{}{}", out(&o), err(&o));
    // real: the connection of its type, the secret by reference, the instance external and healthy
    let o = e.cmd(&["connect", "keycloak", "--endpoint", &ep, "--credentials", "env:KC_TEST_SECRET", "--field", "realm=ao", "--field", "client_id=ao-gui"]).env("KC_TEST_SECRET", "s3cr3t-value").output().unwrap();
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    let text = std::fs::read_to_string(&conn).unwrap();
    assert!(text.contains(&format!("base_url: {ep}")) && text.contains("realm: ao") && text.contains("client_secret_env: KC_TEST_SECRET") && !text.contains("s3cr3t-value"), "{text}");
    let inst = std::fs::read_to_string(e.instance("keycloak")).unwrap();
    assert!(inst.contains("form: external") && inst.contains("connection: keycloak/main") && !inst.contains("s3cr3t-value"), "{inst}");
    let v = e.json(&["show", "instance", "keycloak"]);
    assert_eq!((&v["form"], &v["connection"], &v["health"]["status"]), (&serde_json::json!("external"), &serde_json::json!("keycloak/main"), &serde_json::json!("ok")));
    let o = e.cmd(&["check", "connection", "keycloak/main"]).env("KC_TEST_SECRET", "s3cr3t-value").output().unwrap();
    assert!(o.status.success(), "{}{}", out(&o), err(&o));
    // an existing connection is not overwritten unasked
    let o = e.run(&["connect", "keycloak", "--endpoint", &ep]);
    assert!(o.status.code() == Some(4) && err(&o).contains("--replace true"), "{}", err(&o));
    // the endpoint gone: recorded, exit 1, the probe says why
    drop(l);
    let o = e.cmd(&["connect", "keycloak", "--endpoint", &ep, "--credentials", "env:KC_TEST_SECRET", "--replace"]).env("KC_TEST_SECRET", "s3cr3t-value").output().unwrap();
    assert_eq!(o.status.code(), Some(1), "{}{}", out(&o), err(&o));
    assert_eq!(e.json(&["show", "instance", "keycloak"])["health"]["status"], "failed");
    let o = e.run(&["show", "instance", "keycloak", "--probe"]);
    assert!(o.status.code() == Some(1) && out(&o).contains("probe now           failed"), "{}{}", out(&o), err(&o));
    // a provider with no connection type: the endpoint and the reference alone
    let o = e.run(&["connect", "postgresql", "--endpoint", "db1.invalid:5432", "--credentials", "file:/etc/ao/pg-password"]);
    assert_eq!(o.status.code(), Some(1), "recorded, not reached: {}", err(&o));
    let inst = std::fs::read_to_string(e.instance("postgresql")).unwrap();
    assert!(inst.contains("form: external") && inst.contains("credentials: file:/etc/ao/pg-password"), "{inst}");
}

// tests: provision, connect, set instance, list instances, show instance
#[test]
fn under_the_latch_nothing_is_provided_connected_or_recorded() {
    let e = estate();
    let latched = |args: &[&str]| e.cmd(args).env("AO_DRY_RUN", "1").output().unwrap();
    // provision, connect: their own dry run, even told `--dry-run false`
    for flag in [&[][..], &["--dry-run", "false"]] {
        let call: Vec<&str> = ["provision", "postgresql", "--form", "container", "--platform", "podman:///user"].iter().chain(flag).copied().collect();
        let o = latched(&call);
        assert!(o.status.success() && out(&o).contains("DRY RUN"), "{call:?}: {}{}", out(&o), err(&o));
        assert!(e.calls().lines().all(|l| l.contains("--dry-run true")), "{}", e.calls());
        let call: Vec<&str> = ["connect", "keycloak", "--endpoint", "https://sso.example.com", "--credentials", "env:X"].iter().chain(flag).copied().collect();
        let o = latched(&call);
        assert!(o.status.success() && out(&o).contains("DRY RUN"), "{call:?}: {}{}", out(&o), err(&o));
        // set instance has no dry run of its own: reported, not run
        let call: Vec<&str> = ["set", "instance", "postgresql", "--form", "external", "--endpoint", "db1:5432"].iter().chain(flag).copied().collect();
        let o = latched(&call);
        assert!(o.status.success() && out(&o).contains("DRY RUN") && out(&o).contains("it was not run"), "{call:?}: {}{}", out(&o), err(&o));
    }
    assert!(!e.home.join("config").exists(), "something was recorded under the latch");
    assert!(!e.data.join("state/prvd/instances.jsonl").exists());
    // the reads run
    let o = latched(&["list", "instances", "--all"]);
    assert!(o.status.success() && out(&o).contains("postgresql") && !out(&o).contains("DRY RUN"), "{}{}", out(&o), err(&o));
    let o = latched(&["show", "instance", "postgresql"]);
    assert!(o.status.success() && !out(&o).contains("DRY RUN"), "{}{}", out(&o), err(&o));
}
