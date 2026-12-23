//! A secret: referenced, read when needed, zeroized when dropped, never
//! printed; and the private directory a child process reads one from.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use zeroize::Zeroize;

use crate::ConnError;

/// A secret value. `Debug` shows `Secret(***)`; there is no `Display`; the
/// bytes are overwritten when it drops.
pub struct Secret(String);

impl Secret {
    pub fn new(s: String) -> Secret {
        Secret(s)
    }
    /// The value — for handing to a client or a child's environment, never
    /// for printing.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(***)")
    }
}

/// How a secret is referenced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecretRef {
    /// `<field>_file`: a file of mode 0600 or stricter
    File(PathBuf),
    /// `<field>_env`: a variable of the engine's or service's environment
    Env(String),
    /// `<field>_ref`: a secret store, fndn `ProviderSpec` grammar
    /// (`keyfile:<path>`, `vault-kv:addr=…;path=…;field=…`, `vault-transit:…`),
    /// or `vault:<connection>/<path>#<field>` — a field of a KV v2 secret
    /// read through the `vault` connection `<connection>` (HashiCorp Vault
    /// or OpenBao; the reference ao-safe's `vault-kv` backend reads too),
    /// or `safe://<store>/<path>#<field>` — the estate's secret store, read
    /// through safe's resolver ([`crate::safe`])
    Ref(String),
}

impl SecretRef {
    /// From a reference form (`_file` · `_env` · `_ref`) and its value; a
    /// relative file is relative to the connection's directory, else — when
    /// it is not there — to the estate's secrets directory
    /// ([`secrets_dir`], the setting `prvd.secrets.dir`).
    pub fn from_form(suffix: &str, value: &str, dir: &Path) -> Result<SecretRef, ConnError> {
        let v = value.trim();
        if v.is_empty() {
            return Err(ConnError::Invalid(format!("an empty secret reference ({suffix})")));
        }
        match suffix {
            "_file" => {
                let p = PathBuf::from(v);
                Ok(SecretRef::File(if p.is_absolute() { p } else { relative_secret_file(&p, dir, secrets_dir().as_deref()) }))
            }
            "_env" => {
                if !v.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || v.starts_with(|c: char| c.is_ascii_digit()) {
                    return Err(ConnError::Invalid(format!("`{v}` is not an environment variable name")));
                }
                Ok(SecretRef::Env(v.to_string()))
            }
            "_ref" => {
                if crate::safe::is_ref(v) {
                    return Ok(SecretRef::Ref(v.to_string()));
                }
                let (scheme, rest) = v.split_once(':').unwrap_or(("", ""));
                if scheme == "vault" {
                    // the shape is checked where it is written, not where it is read
                    crate::reference::KvRef::parse(rest)?;
                    return Ok(SecretRef::Ref(v.to_string()));
                }
                if !["keyfile", "vault-kv", "vault-transit"].contains(&scheme) {
                    return Err(ConnError::Invalid(format!("secret reference `{v}`: the scheme is safe:// · keyfile: · vault: · vault-kv: · vault-transit:")));
                }
                Ok(SecretRef::Ref(v.to_string()))
            }
            other => Err(ConnError::Invalid(format!("`{other}` is not a secret reference form (_file · _env · _ref)"))),
        }
    }

    /// The form's word, for listings: `file` · `env` · `ref`.
    pub fn form(&self) -> &'static str {
        match self {
            SecretRef::File(_) => "file",
            SecretRef::Env(_) => "env",
            SecretRef::Ref(_) => "ref",
        }
    }

    /// Where it points — a path, a variable name, a store reference; never
    /// the secret.
    pub fn target(&self) -> String {
        match self {
            SecretRef::File(p) => p.display().to_string(),
            SecretRef::Env(v) => v.clone(),
            SecretRef::Ref(r) if r.starts_with("vault:") || crate::safe::is_ref(r) => r.clone(),
            SecretRef::Ref(r) => r.split(';').filter(|p| !p.contains("token")).collect::<Vec<_>>().join(";"),
        }
    }

    /// Read the secret; a `vault:` reference's connection is found from
    /// the environment (`AO_HOME`, `AO_CONNECTIONS_DIR`).
    pub fn read(&self) -> Result<Secret, ConnError> {
        self.read_in(None)
    }

    /// Read the secret; a `vault:` reference's connection is found by
    /// `resolver` (None: from the environment).
    pub fn read_in(&self, resolver: Option<&crate::Resolver>) -> Result<Secret, ConnError> {
        match self {
            SecretRef::File(p) => secret_file(p),
            SecretRef::Env(v) => std::env::var(v)
                .ok()
                .filter(|s| !s.is_empty())
                .map(Secret::new)
                .ok_or_else(|| ConnError::MissingEnv { var: v.clone() }),
            SecretRef::Ref(r) => {
                if crate::safe::is_ref(r) {
                    return crate::safe::read(r, "a connection's secret");
                }
                let (scheme, rest) = r.split_once(':').unwrap_or((r.as_str(), ""));
                if scheme == "keyfile" {
                    let path = rest.strip_prefix("path=").unwrap_or(rest);
                    return secret_file(Path::new(path));
                }
                if scheme == "vault-kv" {
                    return read_vault_kv(rest);
                }
                if scheme == "vault" {
                    return read_vault_ref(rest, resolver);
                }
                Err(ConnError::Unsupported(format!(
                    "the secret store `{scheme}:` has no resolver in this build yet — reference the secret by _file, _env, safe://, keyfile: or vault-kv:"
                )))
            }
        }
    }

    /// Can it be read now? (the check of `connections check`: the file's
    /// mode, the variable's presence) — the value is dropped at once.
    pub fn probe(&self) -> Result<(), ConnError> {
        self.read().map(drop)
    }

    /// The same, a `vault:` reference's connection found by `resolver`.
    pub fn probe_in(&self, resolver: &crate::Resolver) -> Result<(), ConnError> {
        self.read_in(Some(resolver)).map(drop)
    }
}

/// The variable of the setting `prvd.secrets.dir`.
pub const SECRETS_DIR_ENV: &str = "AO_PRVD_SECRETS_DIR";

/// THE ESTATE'S SECRETS DIRECTORY (the setting `prvd.secrets.dir`,
/// `AO_PRVD_SECRETS_DIR`): where a connection's relative `<field>_file` is
/// looked for when it is not beside the connection. Empty or unset:
/// `$AO_HOME/secrets`; no AO_HOME either: none.
pub fn secrets_dir() -> Option<PathBuf> {
    secrets_dir_of(std::env::var(SECRETS_DIR_ENV).ok().as_deref(), fndn_prim::place::home_given(&|k| std::env::var(k).ok()).as_deref())
}

/// [`secrets_dir`] from the setting's text and the installation.
pub fn secrets_dir_of(setting: Option<&str>, home: Option<&Path>) -> Option<PathBuf> {
    match setting.map(str::trim).filter(|v| !v.is_empty()) {
        Some(d) => Some(PathBuf::from(d)),
        None => home.map(|h| h.join("secrets")),
    }
}

/// Where a relative `<field>_file` is: beside the connection (`dir`) when
/// a file is there, else in the secrets directory when a file is there,
/// else beside the connection (the place the error names).
pub fn relative_secret_file(rel: &Path, dir: &Path, secrets: Option<&Path>) -> PathBuf {
    let beside = dir.join(rel);
    if beside.exists() {
        return beside;
    }
    match secrets.map(|s| s.join(rel)) {
        Some(p) if p.exists() => p,
        _ => beside,
    }
}

/// The text of a secret file (a regular file of this account, mode 0600 or
/// stricter, no symlink; one line end dropped).
pub fn secret_file(p: &Path) -> Result<Secret, ConnError> {
    fndn_prim::secret::secret_text(p).map(Secret::new).map_err(ConnError::Invalid)
}

static SEQ: AtomicU64 = AtomicU64::new(0);

/// A private directory for secret files a child process reads (0700, each
/// file created fresh at 0600), removed when it drops — after the run, on
/// failure and on an early return alike. (The pattern of ao-extr's db
/// drivers, now the fleet's.)
#[derive(Debug)]
pub struct SecretDir {
    path: PathBuf,
}

impl SecretDir {
    /// A new private directory under [`std::env::temp_dir`] (TMPDIR).
    pub fn new(label: &str) -> io::Result<Self> {
        Self::new_in(&std::env::temp_dir(), label)
    }

    /// A new private directory under `parent`.
    pub fn new_in(parent: &Path, label: &str) -> io::Result<Self> {
        let label: String = label.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect();
        for _ in 0..64 {
            let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
            let name = format!("ao-secret-{label}-{}-{}-{nanos:08x}", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed));
            let path = parent.join(name);
            let mut b = std::fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                b.mode(0o700);
            }
            match b.create(&path) {
                Ok(()) => return Ok(Self { path }),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::new(io::ErrorKind::AlreadyExists, "no free secret directory name"))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Create `name` (one path component) with mode 0600 — never an
    /// existing file — and write `contents`. Returns its path.
    pub fn write(&self, name: &str, contents: &[u8]) -> io::Result<PathBuf> {
        if name.is_empty() || name.contains('/') || name == "." || name == ".." {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "a secret file name is one path component"));
        }
        let path = self.path.join(name);
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            o.mode(0o600);
        }
        let mut f = o.open(&path)?;
        f.write_all(contents)?;
        f.sync_all()?;
        Ok(path)
    }
}

impl Drop for SecretDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

/// THE `vault-kv:` REFERENCE (fndn's ProviderSpec grammar):
/// `vault-kv:addr=<https url>;path=<secret path>;field=<field>` with the
/// optional `mount=` (default `secret`), `namespace=`, and the token by
/// `token_env=<VAR>` (default `VAULT_TOKEN`) or `token_file=<0600 file>`.
/// The same KV version 2 read as the `vault:` reference of a connection
/// ([`crate::vault::kv_read`]); the token never appears in an error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultKvSpec {
    pub addr: String,
    pub path: String,
    pub field: String,
    pub mount: Option<String>,
    pub namespace: Option<String>,
    pub token: SecretRef,
}

impl VaultKvSpec {
    /// Parse what follows `vault-kv:`.
    pub fn parse(rest: &str) -> Result<VaultKvSpec, ConnError> {
        let mut kv = std::collections::BTreeMap::new();
        for part in rest.split(';').map(str::trim).filter(|p| !p.is_empty()) {
            let (k, v) = part.split_once('=').ok_or_else(|| ConnError::Invalid(format!("vault-kv: `{part}` is not key=value")))?;
            if !matches!(k.trim(), "addr" | "path" | "field" | "mount" | "namespace" | "token_env" | "token_file") {
                return Err(ConnError::Invalid(format!("vault-kv: `{}` is not one of addr · path · field · mount · namespace · token_env · token_file", k.trim())));
            }
            kv.insert(k.trim().to_string(), v.trim().to_string());
        }
        let need = |k: &str| kv.get(k).filter(|v| !v.is_empty()).cloned().ok_or_else(|| ConnError::Invalid(format!("vault-kv: `{k}=` is required (addr · path · field)")));
        let token = match (kv.get("token_file"), kv.get("token_env")) {
            (Some(f), _) => SecretRef::File(PathBuf::from(f)),
            (None, Some(e)) => SecretRef::from_form("_env", e, Path::new("/"))?,
            (None, None) => SecretRef::Env("VAULT_TOKEN".into()),
        };
        Ok(VaultKvSpec {
            addr: need("addr")?,
            path: need("path")?,
            field: need("field")?,
            mount: kv.get("mount").filter(|v| !v.is_empty()).cloned(),
            namespace: kv.get("namespace").filter(|v| !v.is_empty()).cloned(),
            token,
        })
    }

    /// The connection the read goes through (type `vault`, auth `token`).
    pub fn connection(&self) -> crate::Connection {
        let mut fields = std::collections::BTreeMap::new();
        fields.insert("address".to_string(), serde_yaml::Value::from(self.addr.clone()));
        fields.insert("auth".to_string(), serde_yaml::Value::from("token"));
        if let Some(m) = &self.mount {
            fields.insert("kv_mount".to_string(), serde_yaml::Value::from(m.clone()));
        }
        if let Some(n) = &self.namespace {
            fields.insert("namespace".to_string(), serde_yaml::Value::from(n.clone()));
        }
        let mut secrets = std::collections::BTreeMap::new();
        secrets.insert("token".to_string(), self.token.clone());
        crate::Connection {
            ty: "vault".into(),
            name: "vault-kv".into(),
            path: PathBuf::new(),
            scope: crate::ConnScope::Local,
            variant: None,
            fields,
            secrets,
        }
    }
}

#[cfg(feature = "vault")]
fn read_vault_kv(rest: &str) -> Result<Secret, ConnError> {
    let spec = VaultKvSpec::parse(rest)?;
    crate::vault::kv_read(&spec.connection(), &spec.path, &spec.field)
}

#[cfg(not(feature = "vault"))]
fn read_vault_kv(rest: &str) -> Result<Secret, ConnError> {
    VaultKvSpec::parse(rest)?;
    Err(ConnError::Unsupported("vault-kv: this build has no Vault reader (prvd-conn's feature `vault`)".into()))
}

/// THE `vault:` REFERENCE OF A CONNECTION FILE (`<field>_ref:
/// vault:<connection>/<path>#<field>`): the secret stays in the vault — a
/// HashiCorp Vault or an OpenBao — and is read when it is needed, through
/// the `vault` connection `<connection>` of the installation (its address,
/// its KV mount, its own token by reference). The vault connection's own
/// secrets are never `vault:` references (no read would end).
#[cfg(feature = "vault")]
fn read_vault_ref(rest: &str, resolver: Option<&crate::Resolver>) -> Result<Secret, ConnError> {
    let k = crate::reference::KvRef::parse(rest)?;
    let found;
    let resolver = match resolver {
        Some(r) => r,
        None => {
            found = crate::Resolver::from_env(None)?;
            &found
        }
    };
    let ty = crate::ConnType::parse(include_str!("../../../specs/connections/vault.yaml"), "(built in) vault.yaml")?;
    let c = resolver.resolve(&ty, &k.connection)?;
    if c.secrets.values().any(|r| matches!(r, SecretRef::Ref(x) if x.starts_with("vault:"))) {
        return Err(ConnError::Invalid(format!("vault/{}: its own token is a vault: reference — a vault connection logs on with a file, a variable or a key file", c.name)));
    }
    crate::vault::kv_read(&c, &k.path, &k.field)
}

#[cfg(not(feature = "vault"))]
fn read_vault_ref(rest: &str, _resolver: Option<&crate::Resolver>) -> Result<Secret, ConnError> {
    crate::reference::KvRef::parse(rest)?;
    Err(ConnError::Unsupported("vault: this build has no Vault reader (prvd-conn's feature `vault`)".into()))
}
