use super::*;
use std::path::Path;

const SAP: &str = r#"
type: sap
title: SAP system (destination)
variants:
  rfc:
    fields:
      transport: {values: [nwrfc, pyrfc, mock], default: nwrfc}
      rfc: {kind: map}
      xmi.audit_level: {kind: int, default: 1}
    secrets: [password]
    forbidden_inline: [rfc.passwd, rfc.password, rfc.x509cert, rfc.mysapsso2]
  cloud:
    fields: {cloud.url: {kind: url}, cloud.user: {}, cloud.auth: {values: [basic, oauth]}}
    secrets: [password, cloud.client_secret]
legacy_dirs: ["$AO_HOME/config/sap"]
"#;

fn sap() -> ConnType {
    ConnType::parse(SAP, "sap.yaml").unwrap()
}

fn write(p: &Path, text: &str, mode: u32) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).unwrap();
    }
}

#[test]
fn secret_like_names() {
    for s in ["password", "rfc.passwd", "SAP_PASSWORD", "api_key", "cloud.client_secret", "GITHUB_TOKEN", "hmac_secret", "x509cert"] {
        assert!(is_secret_like(s), "{s}");
    }
    for s in ["password_file", "password_env", "token_ref", "SAP_PASSWORD_FILE", "user", "known_hosts_file", "tokens_per_minute", "base_url"] {
        assert!(!is_secret_like(s), "{s}");
    }
    assert!(refuse_secret_env(["SAP_DESTINATION", "SAP_JOB"]).is_ok());
    let e = refuse_secret_env(["SAP_JOB", "SAP_PASSWORD"]).unwrap_err();
    assert!(e.to_string().contains("`SAP_PASSWORD` is a secret written inline"), "{e}");
}

#[test]
fn an_inline_secret_is_refused_by_name() {
    let t = sap();
    let p = Path::new("/x/PRD.yaml");
    for (text, field) in [
        ("rfc: {ashost: h, sysnr: '00', passwd: hunter2}\n", "rfc.passwd"),
        ("transport: nwrfc\npassword: hunter2\n", "password"),
        ("cloud: {url: https://x, client_secret: s}\n", "cloud.client_secret"),
        ("transport: mock\nmy_token: t\n", "my_token"),
    ] {
        match t.instance("PRD", p, ConnScope::Shared, text) {
            Err(ConnError::Inline { field: f, .. }) => assert_eq!(f, field),
            other => panic!("{text}: {other:?}"),
        }
    }
    let e = t.instance("PRD", p, ConnScope::Shared, "password: x\n").unwrap_err().to_string();
    assert!(e.contains("password_file") && e.contains("password_env") && e.contains("password_ref"), "{e}");
}

#[test]
fn references_variants_and_values() {
    let t = sap();
    let p = Path::new("/etc/conn/PRD.yaml");
    let c = t
        .instance("PRD", p, ConnScope::Shared, "transport: pyrfc\nrfc: {ashost: h, sysnr: '00'}\npassword_file: secrets/PRD.password\nknown_hosts_file: /k\n")
        .unwrap();
    assert_eq!(c.variant.as_deref(), Some("rfc"));
    assert_eq!(c.secrets["password"], SecretRef::File("/etc/conn/secrets/PRD.password".into()));
    assert_eq!(c.str_field("rfc.ashost"), Some("h"));
    assert_eq!(c.str_field("known_hosts_file"), Some("/k"), "a plain field ending in _file stays a field");
    let c = t.instance("C", p, ConnScope::Shared, "cloud: {url: https://x, user: u, client_secret_env: CS}\npassword_env: PW\n").unwrap();
    assert_eq!(c.variant.as_deref(), Some("cloud"));
    assert_eq!(c.secrets["cloud.client_secret"], SecretRef::Env("CS".into()));
    let c = t.instance("C", p, ConnScope::Shared, "variant: cloud\n").unwrap();
    assert_eq!(c.variant.as_deref(), Some("cloud"));
    assert!(t.instance("C", p, ConnScope::Shared, "variant: odata\n").unwrap_err().to_string().contains("not one of"));
    assert!(t.instance("C", p, ConnScope::Shared, "transport: carrier-pigeon\n").unwrap_err().to_string().contains("one of nwrfc"));
    assert!(t.instance("C", p, ConnScope::Shared, "xmi: {audit_level: high}\n").unwrap_err().to_string().contains("an int"));
    assert!(t.instance("C", p, ConnScope::Shared, "password_file: a\npassword_env: B\n").unwrap_err().to_string().contains("referenced twice"));
    assert!(t.instance("C", p, ConnScope::Shared, "password_env: 'not a var'\n").is_err());
    assert!(t.instance("C", p, ConnScope::Shared, "password_ref: 'magic:x'\n").is_err());
}

#[test]
fn a_secret_file_must_be_private() {
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("pw");
    write(&f, "s3cret\n", 0o600);
    let s = SecretRef::File(f.clone()).read().unwrap();
    assert_eq!(s.expose(), "s3cret");
    assert_eq!(format!("{s:?}"), "Secret(***)");
    write(&f, "s3cret\n", 0o640);
    match SecretRef::File(f.clone()).read() {
        Err(ConnError::Invalid(e)) => assert!(e.contains("0640"), "{e}"),
        other => panic!("{other:?}"),
    }
    let e = SecretRef::File(f).probe().unwrap_err().to_string();
    assert!(e.contains("chmod 600") && !e.contains("s3cret"), "{e}");
}

#[test]
fn env_and_store_references() {
    std::env::set_var("PRVD_TEST_PW", "from-env");
    assert_eq!(SecretRef::Env("PRVD_TEST_PW".into()).read().unwrap().expose(), "from-env");
    assert_eq!(SecretRef::Env("PRVD_TEST_UNSET_X".into()).read().unwrap_err(), ConnError::MissingEnv { var: "PRVD_TEST_UNSET_X".into() });
    // vault-kv: the token is required (VAULT_TOKEN by default) and named, never shown
    std::env::remove_var("VAULT_TOKEN");
    let e = SecretRef::Ref("vault-kv:addr=https://v.example;path=a;field=b".into()).read().unwrap_err();
    assert!(e.to_string().contains("VAULT_TOKEN") || matches!(e, ConnError::Unsupported(_)), "{e:?}");
    let e = SecretRef::Ref("vault-kv:addr=https://v;path=a".into()).read().unwrap_err();
    assert!(e.to_string().contains("field="), "{e}");
    assert!(SecretRef::Ref("vault-kv:addr=https://v;path=a;field=b;bogus=1".into()).read().unwrap_err().to_string().contains("bogus"));
    let s = VaultKvSpec::parse("addr=https://v:8200;path=app/db;field=pw;mount=kv;namespace=ns1;token_env=MY_TOK").unwrap();
    assert_eq!((s.addr.as_str(), s.path.as_str(), s.field.as_str(), s.mount.as_deref(), s.namespace.as_deref()), ("https://v:8200", "app/db", "pw", Some("kv"), Some("ns1")));
    assert_eq!(s.token, SecretRef::Env("MY_TOK".into()));
    assert_eq!(s.connection().str_field("kv_mount"), Some("kv"));
    let d = tempfile::tempdir().unwrap();
    let f = d.path().join("k");
    write(&f, "key", 0o600);
    assert_eq!(SecretRef::Ref(format!("keyfile:{}", f.display())).read().unwrap().expose(), "key");
}

#[test]
fn local_first_then_shared_then_legacy() {
    let d = tempfile::tempdir().unwrap();
    let h = d.path();
    let r = Resolver::new(h, Some("wfen"));
    let t = sap();
    write(&h.join("config/sap/OLD.yaml"), "transport: mock\n", 0o644);
    write(&h.join("config/connections/sap/PRD.yaml"), "transport: nwrfc\n", 0o644);
    write(&h.join("config/wfen/connections/sap/PRD.yaml"), "transport: mock\n", 0o644);
    let c = r.resolve(&t, "PRD").unwrap();
    assert_eq!((c.scope, c.str_field("transport")), (ConnScope::Local, Some("mock")));
    let shared = Resolver::new(h, None).resolve(&t, "PRD").unwrap();
    assert_eq!(shared.scope, ConnScope::Shared);
    std::env::remove_var("AO_HOME");
    let c = r.resolve(&t, "OLD").unwrap();
    assert_eq!(c.scope, ConnScope::Legacy);
    match r.resolve(&t, "NONE") {
        Err(ConnError::NotFound { searched, .. }) => assert_eq!(searched.len(), 3),
        other => panic!("{other:?}"),
    }
    assert!(matches!(r.resolve(&t, "../x"), Err(ConnError::Invalid(_))));
    let l = r.list(&[&t]);
    let names: Vec<_> = l.iter().map(|(_, n, s, _)| (n.as_str(), s.as_str())).collect();
    assert_eq!(names, vec![("PRD", "local"), ("OLD", "legacy")]);
}

#[test]
fn the_name_by_precedence() {
    std::env::remove_var("AO_CONNECTION_NETAPP_ONTAP");
    assert_eq!(select_name(None, None, "netapp-ontap"), "default");
    std::env::set_var("AO_CONNECTION_NETAPP_ONTAP", "env");
    assert_eq!(select_name(None, None, "netapp-ontap"), "env");
    assert_eq!(select_name(None, Some("step"), "netapp-ontap"), "step");
    assert_eq!(select_name(Some("flag"), Some("step"), "netapp-ontap"), "flag");
    assert_eq!(select_name(Some(" "), None, "netapp-ontap"), "env");
    std::env::remove_var("AO_CONNECTION_NETAPP_ONTAP");
}

#[test]
fn a_type_is_checked() {
    assert!(ConnType::parse("type: X_y\ntitle: t\n", "a").is_err());
    let e = ConnType::parse("type: x\ntitle: t\nfields: {password: {}}\n", "a").unwrap_err().to_string();
    assert!(e.contains("looks like a secret"), "{e}");
    // a field of fixed values names how a secret is presented, it is none
    assert!(ConnType::parse("type: x\ntitle: t\nfields: {token_auth: {values: [basic, post]}}\n", "a").is_ok());
    let e = ConnType::parse("type: x\ntitle: t\nsecrets: [password_file]\n", "a").unwrap_err().to_string();
    assert!(e.contains("reference suffix"), "{e}");
}

#[test]
fn the_secret_dir_is_private_and_goes() {
    let d = tempfile::tempdir().unwrap();
    let path;
    {
        let s = SecretDir::new_in(d.path(), "db pg").unwrap();
        path = s.path().to_path_buf();
        let f = s.write("pw", b"x").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o700);
            assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600);
        }
        assert!(s.write("pw", b"y").is_err(), "never an existing file");
        assert!(s.write("../x", b"y").is_err());
    }
    assert!(!path.exists());
}

/// `vault-kv:` reads one field of a KV v2 secret, as `vault:` does — here
/// against a stand-in server on the loopback that checks the token header.
#[cfg(feature = "vault")]
#[test]
fn a_vault_kv_reference_reads_the_field() {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (mut c, _) = l.accept().unwrap();
        let mut buf = [0u8; 4096];
        let n = c.read(&mut buf).unwrap();
        let req = String::from_utf8_lossy(&buf[..n]).to_string();
        let ok = req.starts_with("GET /v1/kv/data/app/db ") && req.to_ascii_lowercase().contains("x-vault-token: tok-123");
        let body = if ok { r#"{"data":{"data":{"password":"s3cret"}}}"# } else { r#"{"errors":["permission denied"]}"# };
        let status = if ok { "200 OK" } else { "403 Forbidden" };
        write!(c, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
        req
    });
    std::env::set_var("PRVD_TEST_VKV_TOKEN", "tok-123");
    let r = SecretRef::Ref(format!("vault-kv:addr=http://127.0.0.1:{port};path=app/db;field=password;mount=kv;token_env=PRVD_TEST_VKV_TOKEN"));
    let v = r.read().unwrap();
    assert_eq!(v.expose(), "s3cret");
    let req = server.join().unwrap();
    assert!(req.contains("/v1/kv/data/app/db"), "{req}");
    // the reference's own text names no token
    assert!(!r.target().contains("tok-123"));
}

/// `<field>_ref: vault:<connection>/<path>#<field>` — the secret stays in
/// the vault and is read through the installation's `vault` connection
/// (here a stand-in server on the loopback; the token by a variable).
#[cfg(feature = "vault")]
#[test]
fn a_vault_reference_in_a_connection_reads_through_the_vault_connection() {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (mut c, _) = l.accept().unwrap();
        let mut buf = [0u8; 4096];
        let n = c.read(&mut buf).unwrap();
        let req = String::from_utf8_lossy(&buf[..n]).to_string();
        let ok = req.starts_with("GET /v1/kv/data/ao/sso ") && req.to_ascii_lowercase().contains("x-vault-token: tok-456");
        let body = if ok { r#"{"data":{"data":{"client_secret":"from-the-vault"}}}"# } else { r#"{"errors":["permission denied"]}"# };
        write!(c, "HTTP/1.1 {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", if ok { "200 OK" } else { "403 Forbidden" }, body.len()).unwrap();
    });
    let d = tempfile::tempdir().unwrap();
    let vdir = d.path().join("config/connections/vault");
    std::fs::create_dir_all(&vdir).unwrap();
    std::fs::write(vdir.join("main.yaml"), format!("address: http://127.0.0.1:{port}\nkv_mount: kv\ntoken_env: PRVD_TEST_VREF_TOKEN\n")).unwrap();
    std::fs::write(vdir.join("loop.yaml"), "address: http://127.0.0.1:1\ntoken_ref: 'vault:main/ao/x#token'\n").unwrap();
    std::env::set_var("PRVD_TEST_VREF_TOKEN", "tok-456");
    let resolver = Resolver::new(d.path(), None);

    // the reference form is checked where it is written
    let r = SecretRef::from_form("_ref", "vault:main/ao/sso#client_secret", d.path()).unwrap();
    assert_eq!(r, SecretRef::Ref("vault:main/ao/sso#client_secret".into()));
    for bad in ["vault:main/ao/sso", "vault:#x", "vault:main/../x#f"] {
        assert!(SecretRef::from_form("_ref", bad, d.path()).is_err(), "{bad}");
    }
    // where it points is the reference itself — also when its field is named `token`
    assert_eq!(r.target(), "vault:main/ao/sso#client_secret");
    assert_eq!(SecretRef::Ref("vault:main/ao/api#token".into()).target(), "vault:main/ao/api#token");
    assert_eq!(r.read_in(Some(&resolver)).unwrap().expose(), "from-the-vault");
    server.join().unwrap();
    // a vault connection that is not there is named; one whose own token is in a vault is refused
    let e = SecretRef::Ref("vault:nope/ao/sso#x".into()).read_in(Some(&resolver)).unwrap_err().to_string();
    assert!(e.contains("nope"), "{e}");
    let e = SecretRef::Ref("vault:loop/ao/sso#x".into()).read_in(Some(&resolver)).unwrap_err().to_string();
    assert!(e.contains("its own token is a vault: reference"), "{e}");
}

/// `safe://` in a `_ref`: read through safe's resolver (a stand-in
/// `aoex-safe` here: the value for the one reference it knows, the store's
/// refusal otherwise); the connection keeps the reference, the value is
/// never in an error.
#[test]
fn safe_references_through_safes_resolver() {
    let d = tempfile::tempdir().unwrap();
    let bin = d.path().join("aoex-safe");
    std::fs::write(
        &bin,
        "#!/bin/sh\n[ \"$1 $2 $3 $4 $5 $6\" = 'resolve ref --reference safe://bao/kv/ao/connections/ssh/host1#password --family prvd' ] && [ \"$AO_SAFE_RESOLVING\" = 1 ] && [ -z \"$AO_ACCESS_TOKEN\" ] && { printf 'pw-from-bao\\n'; exit 0; }\necho \"aoex safe: $4: no such secret in the store bao\" >&2; exit 1\n",
    )
    .unwrap();
    make_executable(&bin);
    std::env::set_var(crate::safe::BIN_ENV, &bin);
    let r = SecretRef::from_form("_ref", "safe://bao/kv/ao/connections/ssh/host1#password", d.path()).unwrap();
    assert_eq!(r.target(), "safe://bao/kv/ao/connections/ssh/host1#password");
    std::env::set_var("AO_ACCESS_TOKEN", "a-step-token");
    assert_eq!(r.read().unwrap().expose(), "pw-from-bao", "one trailing newline dropped; the step token not handed on");
    std::env::remove_var("AO_ACCESS_TOKEN");
    let e = SecretRef::Ref("safe://bao/kv/ao/connections/ssh/other#password".into()).read().unwrap_err().to_string();
    assert!(e.contains("no such secret"), "{e}");
    // inside safe's resolver no reference is followed again
    std::env::set_var(crate::safe::RESOLVING_ENV, "1");
    assert!(r.read().unwrap_err().to_string().contains("wait on itself"));
    std::env::remove_var(crate::safe::RESOLVING_ENV);
    std::env::remove_var(crate::safe::BIN_ENV);
    // a reference with a blank, or of no known scheme, is refused where it is written
    assert!(SecretRef::from_form("_ref", "safe://bao/kv a#b", d.path()).is_err());
    assert!(SecretRef::from_form("_ref", "conjur:x", d.path()).unwrap_err().to_string().contains("safe://"));
}

/// MAKE A FILE THIS TEST WROTE RUNNABLE, without "Text file busy": a file
/// written by this process is, for a moment, open for writing in every child
/// another test's thread forks just then (the descriptor is closed at that
/// child's exec, not at its fork) — and running a file someone holds open for
/// writing is ETXTBSY. So the file that is run is a fresh copy a child process
/// (`install`) writes and this process only renames into place: no process of
/// this test ever holds the executable open for writing.
fn make_executable(path: impl AsRef<std::path::Path>) {
    let path = path.as_ref();
    let mut fresh = path.as_os_str().to_owned();
    fresh.push(".fresh");
    let st = std::process::Command::new("install").args(["-m", "755"]).arg(path).arg(&fresh).status().expect("run install");
    assert!(st.success(), "install {} failed", path.display());
    std::fs::rename(&fresh, path).unwrap();
}

// tests: check connection, show connection
#[test]
fn a_relative_secret_file_is_found_beside_the_connection_then_in_the_secrets_directory() {
    let d = tempfile::tempdir().unwrap();
    let (conn, secrets) = (d.path().join("config/connections/sap"), d.path().join("secrets"));
    // the setting's text wins, else $AO_HOME/secrets, else none
    assert_eq!(secrets_dir_of(Some(" /appl/ao/secrets "), Some(d.path())), Some(PathBuf::from("/appl/ao/secrets")));
    assert_eq!(secrets_dir_of(Some(""), Some(d.path())), Some(secrets.clone()));
    assert_eq!(secrets_dir_of(None, None), None);
    // nowhere: beside the connection is the place the error names
    assert_eq!(relative_secret_file(Path::new("sap/PRD.password"), &conn, Some(&secrets)), conn.join("sap/PRD.password"));
    // only in the secrets directory
    write(&secrets.join("sap/PRD.password"), "s3cret\n", 0o600);
    let found = relative_secret_file(Path::new("sap/PRD.password"), &conn, Some(&secrets));
    assert_eq!(found, secrets.join("sap/PRD.password"));
    assert_eq!(secret_file(&found).unwrap().expose(), "s3cret");
    // beside the connection wins
    write(&conn.join("sap/PRD.password"), "beside\n", 0o600);
    assert_eq!(relative_secret_file(Path::new("sap/PRD.password"), &conn, Some(&secrets)), conn.join("sap/PRD.password"));
    assert_eq!(relative_secret_file(Path::new("sap/PRD.password"), &conn, None), conn.join("sap/PRD.password"));
}
