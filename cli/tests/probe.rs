//! `probe` AGAINST THE HOST: an estate whose family wfen holds two
//! providers, one calling a vendor tool that is on this host's PATH (`sh`),
//! one a tool that is on no PATH. The compiled binary probes them — the
//! first ok, the second with the tool it misses named — records each
//! result, and the audit shows the probe that turned; a later probe of the
//! same result records no new turn.

use std::path::Path;
use std::process::Command;

fn write(p: &Path, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn prvd(home: &Path, data: &Path, args: &[&str]) -> (bool, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_aoex-prvd"))
        .args(args)
        .env("AO_HOME", home)
        .env("AO_DATA", data)
        .env("PATH", "/usr/bin:/bin")
        .env_remove("AO_OUTPUT")
        .env_remove("AO_MODE")
        .env_remove("AO_CONNECTIONS_DIR")
        .output()
        .unwrap();
    (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

fn part(provider: &str, tool: &str) -> String {
    format!(
        "provider: {provider}\ntitle: {provider}\nvendor: V\nwhat: W\nclass: workload\nsubclass: hpc-batch\nversion: 1.0.0\nstate: live\nlicence: Proprietary\nrequires: {{tools: [{tool}]}}\ncontributes:\n  - {{point: wfen.runner, name: {provider}, load: builtin, crate: wfen-lib-runner-{provider}}}\n"
    )
}

// tests: probe
#[test]
fn probe_finds_the_vendor_tools_on_the_hosts_path_and_names_a_missing_one() {
    let d = tempfile::tempdir().unwrap();
    let (home, data) = (d.path().join("appl"), d.path().join("data"));
    write(&home.join("wfen/specs/extension-points.yaml"), "family: wfen\npoints:\n  - {id: wfen.runner, contract: 1, what: runs one step, external: false}\n");
    write(&home.join("wfen/specs/providers/shell.yaml"), &part("shell", "sh"));
    write(&home.join("wfen/specs/providers/ghost.yaml"), &part("ghost", "no-such-vendor-tool-xyz"));
    std::fs::create_dir_all(&data).unwrap();
    let (_, out, err) = prvd(&home, &data, &["probe", "--family", "wfen", "--output", "json"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}{err}"));
    let by: std::collections::BTreeMap<String, (bool, Vec<String>)> = v["probes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (p["provider"].as_str().unwrap().to_string(), (p["ok"].as_bool().unwrap(), p["findings"].as_array().unwrap().iter().map(|f| f.as_str().unwrap().to_string()).collect())))
        .collect();
    assert_eq!(by["shell"], (true, vec![]), "sh is on this host's PATH");
    assert!(!by["ghost"].0 && by["ghost"].1[0].contains("no-such-vendor-tool-xyz is not on PATH"), "{by:?}");
    // the result is recorded: the status shows it, the audit has the turn once
    let (_, status, _) = prvd(&home, &data, &["status", "--family", "wfen"]);
    assert!(status.contains("shell") && status.contains("ghost"), "{status}");
    prvd(&home, &data, &["probe", "--provider", "ghost", "--family", "wfen"]);
    let (_, audit, _) = prvd(&home, &data, &["audit", "--provider", "ghost"]);
    assert_eq!(audit.lines().filter(|l| l.contains("probe")).count(), 1, "a probe that did not turn is not audited again: {audit}");
}
