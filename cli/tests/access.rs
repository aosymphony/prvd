//! Who may call prvd: every command is asked for (ao-clap's access check), the
//! declared right first. A scratch installation; the account check is a
//! stand-in that refuses and writes down what it was asked.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};

fn exe(p: &Path, text: &str) {
    std::fs::write(p, text).unwrap();
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A call as an account that holds nothing: its answer, and what was asked.
fn call(d: &Path, args: &[&str]) -> (Output, String) {
    call_as(d, &[], args)
}

/// A call as an account that holds the rights `holds`.
fn call_as(d: &Path, holds: &[&str], args: &[&str]) -> (Output, String) {
    let asked = d.join("asked");
    let _ = std::fs::remove_file(&asked);
    std::fs::create_dir_all(d.join("plug")).unwrap();
    std::fs::create_dir_all(d.join("home")).unwrap();
    std::fs::create_dir_all(d.join("data")).unwrap();
    let held: Vec<String> = holds.iter().map(|h| format!("*'--permission={h} '*")).collect();
    let held = if held.is_empty() { "nobody".to_string() } else { held.join("|") };
    exe(
        &d.join("plug/aoex-usrm"),
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> {}\ncase \"$*\" in {held}) echo '{{\"allowed\":true,\"user\":\"vic\",\"via\":\"session\",\"reason\":\"\"}}'; exit 0;; esac\necho '{{\"allowed\":false,\"user\":\"vic\",\"via\":\"session\",\"reason\":\"vic holds nothing\"}}'\nexit 3\n",
            asked.display()
        ),
    );
    let o = Command::new(env!("CARGO_BIN_EXE_aoex-prvd"))
        .args(args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", d)
        .env("AO_HOME", d.join("home"))
        .env("AO_DATA", d.join("data"))
        .env("AO_PLUGIN_DIR", d.join("plug"))
        .env("AO_ACCESS_CLI", "enforce")
        .output()
        .unwrap();
    (o, std::fs::read_to_string(&asked).unwrap_or_default())
}

/// Refused by the access check (prvd's own refusals exit with 3 as well).
fn refused(o: &Output) -> bool {
    o.status.code() == Some(3) && String::from_utf8_lossy(&o.stderr).contains("access refused:")
}

// tests: read secret
#[test]
fn a_secret_is_not_handed_to_an_account_without_the_right() {
    let t = tempfile::tempdir().unwrap();
    let f = t.path().join("secret");
    std::fs::write(&f, "scratch-value").unwrap();
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600)).unwrap();
    let (o, asked) = call(t.path(), &["read", "secret", "--secret", &format!("file:{}", f.display())]);
    assert!(!String::from_utf8_lossy(&o.stdout).contains("scratch-value"), "handed over; asked: {asked:?}");
    assert!(!o.status.success());
}

// tests: suspend
#[test]
fn a_change_of_a_provider_asks_for_the_declared_right() {
    let t = tempfile::tempdir().unwrap();
    let (o, asked) = call(t.path(), &["suspend", "--provider", "slurm", "--family", "wfen", "--reason", "x"]);
    assert!(refused(&o), "asked: {asked:?} {}", String::from_utf8_lossy(&o.stderr));
    assert!(asked.contains("--permission=provider-admin"), "{asked:?}");
}

// tests: suspend, resume, read secret
#[test]
fn every_way_to_write_a_call_asks_for_the_same_right() {
    let t = tempfile::tempdir().unwrap();
    for (args, right) in [
        (&["wfen", "suspend", "--provider", "slurm", "--reason", "x"][..], "provider-admin"),
        (&["--family", "wfen", "suspend", "--provider", "slurm", "--reason", "x"][..], "provider-admin"),
        (&["wfen", "resume", "--provider", "slurm"][..], "provider-operator"),
        (&["set", "instance", "--provider", "slurm", "--form", "external"][..], "provider-admin"),
        (&["instance", "set", "--provider", "slurm", "--form", "external"][..], "provider-admin"),
        (&["wfen", "status"][..], "read"),
    ] {
        let (o, asked) = call(t.path(), args);
        assert!(refused(&o), "{args:?}: {asked:?} {}", String::from_utf8_lossy(&o.stderr));
        assert!(asked.contains(&format!("--permission={right}")), "{args:?}: {asked:?}");
    }
    let f = t.path().join("secret");
    std::fs::write(&f, "scratch-value").unwrap();
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600)).unwrap();
    let secret = format!("file:{}", f.display());
    for args in [&["secret", "read", "--secret", &secret][..], &["wfen", "read", "secret", "--secret", &secret], &["--family", "wfen", "read", "secret", "--secret", &secret]] {
        let (o, asked) = call(t.path(), args);
        assert!(!o.status.success() && !String::from_utf8_lossy(&o.stdout).contains("scratch-value"), "{args:?}: {asked:?}");
        assert!(asked.contains("--permission=micro-commands"), "{args:?}: {asked:?}");
    }
}

// tests: read secret, status
#[test]
fn a_service_with_the_right_still_gets_its_secret() {
    let t = tempfile::tempdir().unwrap();
    let f = t.path().join("secret");
    std::fs::write(&f, "scratch-value").unwrap();
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600)).unwrap();
    // the role ao-service: read and micro-commands
    let (o, asked) = call_as(t.path(), &["read", "micro-commands"], &["read", "secret", "--secret", &format!("file:{}", f.display())]);
    assert_eq!(String::from_utf8_lossy(&o.stdout), "scratch-value", "{asked:?} {}", String::from_utf8_lossy(&o.stderr));
    // and passes the check for what services read (this installation is empty)
    for args in [&["wfen", "status"][..], &["admit", "--family", "prot", "--provider", "podman"]] {
        let (o, asked) = call_as(t.path(), &["read", "micro-commands"], args);
        assert!(!refused(&o) && asked.contains("--permission=read "), "{args:?}: {asked:?} {}", String::from_utf8_lossy(&o.stderr));
    }
}

/// Every command path of the installed cli spec that declares a right.
fn declared(node: &serde_yaml::Value, path: &mut Vec<String>, out: &mut Vec<(Vec<String>, String)>) {
    if let Some(p) = node.get("permission").and_then(|p| p.as_str()) {
        out.push((path.clone(), p.to_string()));
    }
    for (k, sub) in node.get("commands").and_then(|c| c.as_mapping()).into_iter().flatten() {
        path.push(k.as_str().unwrap().to_string());
        declared(sub, path, out);
        path.pop();
    }
}

// tests: activate, deactivate, suspend, resume, provision, deprovision, connect, update, uninstall, start, stop, set instance, add provider, share connection
#[test]
fn every_command_that_declares_a_right_asks_for_it() {
    let t = tempfile::tempdir().unwrap();
    let spec = Path::new(env!("CARGO_MANIFEST_DIR")).join("../specs/run/cli/cli.yaml");
    let spec: serde_yaml::Value = serde_yaml::from_str(&std::fs::read_to_string(spec).unwrap()).unwrap();
    let mut all = Vec::new();
    declared(&spec, &mut Vec::new(), &mut all);
    assert!(all.len() > 15, "{all:?}");
    let mut wrong = Vec::new();
    for (path, right) in &all {
        // an option no parser takes: were the call not refused by the check,
        // the parser refuses it — the command itself never runs here
        let args: Vec<&str> = path.iter().map(String::as_str).chain(["--no-such-option"]).collect();
        let (o, asked) = call(t.path(), &args);
        if !refused(&o) || !asked.contains(&format!("--permission={right} ")) {
            wrong.push(format!("{} ({right}): exit {:?}, asked {asked:?}", path.join(" "), o.status.code()));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn help_and_version_are_shown_to_everyone() {
    let t = tempfile::tempdir().unwrap();
    for args in [&["--help"][..], &["--version"], &["help"], &["help", "forms"], &["suspend", "--help"], &["set", "instance", "--help"]] {
        let (o, asked) = call(t.path(), args);
        assert!(o.status.success() && !o.stdout.is_empty(), "{args:?}: {asked:?} {}", String::from_utf8_lossy(&o.stderr));
    }
    // a --help that is a value is no help
    let (o, asked) = call(t.path(), &["suspend", "--provider", "slurm", "--family", "wfen", "--reason=--help"]);
    assert!(refused(&o), "{asked:?}");
}

// tests: read secret, list
#[test]
fn without_accounts_everything_runs_as_before() {
    let t = tempfile::tempdir().unwrap();
    let f = t.path().join("secret");
    std::fs::write(&f, "scratch-value").unwrap();
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600)).unwrap();
    let bare = |args: &[&str]| Command::new(env!("CARGO_BIN_EXE_aoex-prvd")).args(args).env_clear().env("PATH", "/usr/bin:/bin").env("HOME", t.path()).env("AO_HOME", t.path()).env("AO_DATA", t.path()).env("AO_PLUGIN_DIR", t.path()).output().unwrap();
    let o = bare(&["read", "secret", "--secret", &format!("file:{}", f.display())]);
    assert_eq!(String::from_utf8_lossy(&o.stdout), "scratch-value", "{}", String::from_utf8_lossy(&o.stderr));
    let o = bare(&["list"]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
}

// tests: read secret
#[test]
fn the_engines_proof_opens_the_one_secret_it_names() {
    use command_spec::access_token as tok;
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let (_, _) = call(d, &["--version"]); // the refusing account check
    let key = tok::load_or_create_key(&tok::key_path(&d.join("data"))).unwrap();
    let secret = |n: &str| {
        let f = d.join(n);
        std::fs::write(&f, format!("value-{n}")).unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600)).unwrap();
        ["read".to_string(), "secret".into(), "--secret".into(), format!("file:{}", f.display())]
    };
    let (one, other) = (secret("one"), secret("other"));
    let token = |key: &[u8], argv: String| tok::sign(key, &tok::Claims { argv, ..tok::step_claims("r", "read-credential", "wfen", Some(60), tok::now()) });
    let run = |args: &[String], token: &str| {
        let o = Command::new(env!("CARGO_BIN_EXE_aoex-prvd")).args(args).env_clear().env("PATH", "/usr/bin:/bin").env("HOME", d).env("AO_HOME", d.join("home")).env("AO_DATA", d.join("data")).env("AO_PLUGIN_DIR", d.join("plug"))
            .env("AO_ACCESS_CLI", "enforce").env(tok::TOKEN_ENV, token).env(tok::RUN_ENV, "r").env(tok::STEP_ENV, "read-credential").env("AO_WF_STEP", "read-credential").output().unwrap();
        String::from_utf8_lossy(&o.stdout).into_owned()
    };
    let proof = token(&key, tok::argv_hash(&one));
    assert_eq!(run(&one, &proof), "value-one");
    assert_eq!(run(&other, &proof), "", "another secret");
    assert_eq!(run(&["list".to_string()], &proof), "", "another command");
    assert_eq!(run(&one, &token(b"not the key of this installation", tok::argv_hash(&one))), "", "another key");
}
