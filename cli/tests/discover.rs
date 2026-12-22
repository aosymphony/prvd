//! `discover provider` AGAINST THIS HOST: a scratch installation whose
//! family disc declares discoverers, providers added by hand
//! (`prvd/providers/<id>/provider.yaml`), a listener of the test for
//! "reachable" and a closed port for "not reachable", and a stand-in for
//! `aoex disc` (`AO_PRVD_DISC`) that records its call: the known product's
//! discoverer runs with the endpoint and the credentials REFERENCE, the
//! unknown product is identified where disc identifies and only reached
//! where it does not; the secret's value is in no answer.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const SECRET: &str = "s3cr3t-of-the-filer";

fn write(p: &Path, text: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

struct Estate {
    _dir: tempfile::TempDir,
    home: PathBuf,
    data: PathBuf,
    disc: PathBuf,
    log: PathBuf,
}

impl Estate {
    fn new() -> Estate {
        let d = tempfile::tempdir().unwrap();
        let (home, data, disc, log) = (d.path().join("appl"), d.path().join("data"), d.path().join("fake-disc"), d.path().join("disc.log"));
        std::fs::create_dir_all(&data).unwrap();
        write(&home.join("disc/specs/extension-points.yaml"), "family: disc\npoints:\n  - {id: disc.fabric, contract: 1, what: a fabric, external: false}\n");
        let part = |id: &str, title: &str, vendor: &str, class: &str, name: &str| format!("provider: {id}\ntitle: {title}\nvendor: {vendor}\nwhat: W\nclass: {class}\nversion: 0.1.0\nstate: partial\nlicence: Proprietary\ncontributes:\n  - {{point: disc.fabric@1, name: {name}, load: builtin, crate: x}}\n");
        write(&home.join("disc/specs/providers/netapp-ontap.yaml"), &part("netapp-ontap", "NetApp ONTAP", "NetApp", "storage", "stor-ontap"));
        write(&home.join("disc/specs/providers/postgresql.yaml"), &part("postgresql", "PostgreSQL", "PGDG", "database", "db-pg"));
        // the stand-in for `aoex disc`: its words recorded; `identify` only when told
        write(
            &disc,
            "#!/bin/sh\necho \"$*\" >> \"$FAKE_LOG\"\ncase \"$1\" in\n  identify)\n    [ \"$FAKE_IDENTIFY\" = 1 ] || exit 2\n    [ \"$2\" = --help ] && exit 0\n    echo '{\"kind\":\"storage\",\"vendor\":\"NetApp\",\"product\":\"ONTAP\",\"version\":\"9.14\",\"confidence\":0.9,\"evidence\":[\"443: the ONTAP REST API answers\"],\"components\":[]}' ;;\n  discover)\n    [ \"$FAKE_FAIL\" = 1 ] && { echo 'the array refused the login' >&2; exit 1; }\n    echo '{\"assets\": 3}' ;;\nesac\n",
        );
        std::fs::set_permissions(&disc, std::fs::Permissions::from_mode(0o755)).unwrap();
        Estate { _dir: d, home, data, disc, log }
    }

    fn add(&self, id: &str, more: &str) {
        write(&self.home.join("prvd/providers").join(id).join("provider.yaml"), &format!("provider: {id}\nversion: 0.1.0\nstate: planned\nlicence: Proprietary\ncontributes: []\n{more}"));
    }

    fn prvd(&self, env: &[(&str, &str)], args: &[&str]) -> (i32, String, String) {
        let mut c = Command::new(env!("CARGO_BIN_EXE_aoex-prvd"));
        c.args(args).env("AO_HOME", &self.home).env("AO_DATA", &self.data).env("PATH", "/usr/bin:/bin").env("AO_PRVD_DISC", &self.disc).env("FAKE_LOG", &self.log);
        for v in ["AO_OUTPUT", "AO_MODE", "AO_CONNECTIONS_DIR", "AO_DRY_RUN", "FAKE_IDENTIFY", "FAKE_FAIL", "FILER_CRED"] {
            c.env_remove(v);
        }
        c.envs(env.iter().copied());
        let o = c.output().unwrap();
        (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
    }

    fn calls(&self) -> String {
        std::fs::read_to_string(&self.log).unwrap_or_default()
    }
}

fn json(out: &str, err: &str) -> serde_json::Value {
    serde_json::from_str(out).unwrap_or_else(|e| panic!("{e}: {out}{err}"))
}

// tests: discover provider
#[test]
fn a_known_product_is_discovered_with_its_endpoint_and_the_reference() {
    let e = Estate::new();
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("https://127.0.0.1:{}", l.local_addr().unwrap().port());
    e.add("filer-lab", &format!("title: NetApp ONTAP\nvendor: NetApp\nclass: storage\nsubclass: nas\nendpoint: {endpoint}\ncredentials: env:FILER_CRED\n"));

    // a dry run names the discoverer and its call; nothing is called or kept
    let (code, out, err) = e.prvd(&[], &["discover", "provider", "--id", "filer-lab", "--dry-run", "true", "--output", "json"]);
    let v = json(&out, &err);
    assert_eq!((code, v["state"].as_str(), v["discoverer"]["name"].as_str()), (0, Some("planned"), Some("stor-ontap")), "{out}{err}");
    assert_eq!(e.calls(), "");
    assert!(!e.data.join("state/prvd/discover/filer-lab.json").exists());

    // the reference cannot be read: said by its name, the discoverer not called
    let (code, out, err) = e.prvd(&[], &["discover", "provider", "--id", "filer-lab"]);
    assert_eq!(code, 1, "{out}{err}");
    assert!(err.contains("env:FILER_CRED"), "{err}");
    assert_eq!(e.calls(), "");

    // it runs: the endpoint and the REFERENCE handed to disc, never the value
    let (code, out, err) = e.prvd(&[("FILER_CRED", SECRET)], &["discover", "provider", "--id", "filer-lab", "--output", "json"]);
    let v = json(&out, &err);
    assert_eq!((code, v["state"].as_str(), v["known"].as_bool()), (0, Some("discovered"), Some(true)), "{out}{err}");
    assert_eq!(v["result"]["assets"], 3);
    assert_eq!(e.calls().trim(), format!("discover --kind storage --product ontap --source {endpoint} --credentials env:FILER_CRED"));
    let kept = std::fs::read_to_string(e.data.join("state/prvd/discover/filer-lab.json")).unwrap();
    assert!(kept.contains("\"discovered\""), "{kept}");
    for text in [&out, &err, &kept, &e.calls()] {
        assert!(!text.contains(SECRET), "the secret's value is in an answer: {text}");
    }

    // the discoverer fails: its words, exit 1
    let (code, _, err) = e.prvd(&[("FILER_CRED", SECRET), ("FAKE_FAIL", "1")], &["discover", "provider", "--id", "filer-lab"]);
    assert_eq!(code, 1);
    assert!(err.contains("disc's stor-ontap failed") && err.contains("the array refused the login"), "{err}");

    // nothing listens any more: not reachable, the discoverer not called again
    drop(l);
    let before = e.calls();
    let (code, _, err) = e.prvd(&[("FILER_CRED", SECRET)], &["discover", "provider", "--id", "filer-lab"]);
    assert_eq!(code, 1);
    assert!(err.contains("not reachable:"), "{err}");
    assert_eq!(e.calls(), before);
}

#[test]
fn an_unknown_product_is_reached_or_not() {
    let e = Estate::new();
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    e.add("acme-box", &format!("title: Acme Box\nvendor: Acme\nclass: storage\nsubclass: nas\nendpoint: 127.0.0.1:{port}\n"));
    let (code, out, err) = e.prvd(&[], &["discover", "provider", "--id", "acme-box"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(out.trim(), "acme-box: reachable, no discovery for this product yet");
    let (code, out, err) = e.prvd(&[], &["discover", "provider", "--id", "acme-box", "--output", "json"]);
    let v = json(&out, &err);
    assert_eq!((code, v["state"].as_str(), v["known"].as_bool(), v["identified"].as_bool()), (0, Some("reachable"), Some(false), Some(false)));
    // no discoverer was called: disc was only asked whether it identifies
    assert!(e.calls().lines().all(|c| c == "identify --help"), "{}", e.calls());

    drop(l);
    let (code, out, err) = e.prvd(&[], &["discover", "provider", "--id", "acme-box", "--output", "json"]);
    let v = json(&out, &err);
    assert_eq!((code, v["state"].as_str()), (1, Some("unreachable")), "{out}{err}");
    assert!(v["message"].as_str().unwrap().starts_with("not reachable: 127.0.0.1:"), "{out}");

    // no such provider; no endpoint recorded; credentials that are no reference
    assert_eq!(e.prvd(&[], &["discover", "provider", "--id", "nope"]).0, 3);
    e.add("no-endpoint", "title: Somewhere\n");
    assert_eq!(e.prvd(&[], &["discover", "provider", "--id", "no-endpoint"]).0, 2);
    e.add("typed-secret", &format!("title: X\nendpoint: 127.0.0.1:{port}\ncredentials: {SECRET}\n"));
    let (code, out, err) = e.prvd(&[], &["discover", "provider", "--id", "typed-secret"]);
    assert_eq!(code, 2);
    assert!(!out.contains(SECRET) && !err.contains(SECRET), "{out}{err}");
}

#[test]
fn disc_identifies_the_address_and_its_discoverer_is_the_next_step() {
    let e = Estate::new();
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    e.add("box-17", &format!("title: The box in rack 17\nendpoint: https://127.0.0.1:{port}\ncredentials: env:FILER_CRED\n"));
    let env = [("FAKE_IDENTIFY", "1"), ("FILER_CRED", SECRET)];
    let (code, out, err) = e.prvd(&env, &["discover", "provider", "--id", "box-17", "--output", "json"]);
    let v = json(&out, &err);
    assert_eq!((code, v["state"].as_str(), v["identified"].as_bool()), (0, Some("identified"), Some(true)), "{out}{err}");
    assert_eq!((v["identity"]["kind"].as_str(), v["identity"]["vendor"].as_str(), v["identity"]["product"].as_str()), (Some("storage"), Some("NetApp"), Some("ONTAP")));
    assert_eq!(v["identity"]["evidence"][0], "443: the ONTAP REST API answers");
    assert_eq!((v["next"]["op"].as_str(), v["next"]["product"].as_str()), (Some("discover"), Some("netapp-ontap")));
    assert!(e.calls().contains("identify address --address 127.0.0.1 --credentials env:FILER_CRED --output json"), "{}", e.calls());
    assert!(!e.calls().contains("discover --kind"), "identifying discovers nothing: {}", e.calls());
    let (_, text, _) = e.prvd(&env, &["discover", "provider", "--id", "box-17"]);
    assert!(text.contains("identified: storage · NetApp · ONTAP 9.14 (confidence 0.9)") && text.contains("--product netapp-ontap"), "{text}");

    // the next step: discovered as that product
    let (code, out, err) = e.prvd(&env, &["discover", "provider", "--id", "box-17", "--product", "netapp-ontap", "--output", "json"]);
    let v = json(&out, &err);
    assert_eq!((code, v["state"].as_str()), (0, Some("discovered")), "{out}{err}");
    assert!(e.calls().contains(&format!("discover --kind storage --product ontap --source https://127.0.0.1:{port} --credentials env:FILER_CRED")));
    // a product disc has no discoverer for is refused by name
    assert_eq!(e.prvd(&env, &["discover", "provider", "--id", "box-17", "--product", "acme-os"]).0, 3);
    for text in [&out, &err, &e.calls()] {
        assert!(!text.contains(SECRET));
    }
}

#[test]
fn a_discoverer_that_reads_its_own_config_asks_for_it() {
    let e = Estate::new();
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    e.add("pg-prod", &format!("title: The production database\nproduct: postgresql\nendpoint: 127.0.0.1:{port}\n"));
    let (code, out, err) = e.prvd(&[], &["discover", "provider", "--id", "pg-prod", "--output", "json"]);
    let v = json(&out, &err);
    let config = e.home.join("config/providers/pg-prod/discover.toml");
    assert_eq!((code, v["state"].as_str()), (4, Some("needs-config")), "{out}{err}");
    assert!(v["message"].as_str().unwrap().contains(config.to_str().unwrap()), "{out}");
    assert_eq!(e.calls(), "");
    write(&config, "[connection]\nhost = \"127.0.0.1\"\n");
    let (code, out, err) = e.prvd(&[], &["discover", "provider", "--id", "pg-prod"]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(e.calls().trim(), format!("discover --kind db --product pg --source 127.0.0.1:{port} --config {}", config.display()));
}
