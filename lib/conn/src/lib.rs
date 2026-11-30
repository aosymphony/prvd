//! CONNECTIONS AND SECRETS (ao-ao/docs/md/provider-concept.md §2.4, D5,
//! D16; ruled 2026-10-19).
//!
//! A **connection type** is the shape of how to reach one outside system
//! (its fields, its secret fields, its variants), defined once, in
//! `ao-prvd/specs/connections/<type>.yaml` ([`ConnType`]). A **connection**
//! is a named instance at an installation:
//!
//! * family-local: `$AO_HOME/config/<family>/connections/<type>/<name>.yaml`
//!   (found first — a family can pin its own),
//! * shared: `$AO_HOME/config/connections/<type>/<name>.yaml`
//!   (`AO_CONNECTIONS_DIR` overrides the shared directory),
//! * then the type's `legacy_dirs` (`$AO_HOME/config/sap/<name>.yaml` …),
//!   so nothing written before breaks.
//!
//! A SECRET IS ONLY EVER REFERENCED: `<field>_file` (a file of mode 0600 or
//! stricter — a looser one is refused), `<field>_env` (a variable of the
//! engine's or service's environment) or `<field>_ref` (a secret store,
//! fndn's `ProviderSpec` grammar). An inline secret is refused, naming the
//! field. A [`Secret`] zeroizes on drop and never prints. A child process
//! gets a secret in its own environment variable or in a [`SecretDir`]
//! file — never on argv.

mod reference;
/// `safe://` in a connection's `<field>_ref`: read through safe's resolver.
pub mod safe;
mod secret;
mod types;
/// HashiCorp Vault KV v2 (feature `vault`): the `vault:` references read.
#[cfg(feature = "vault")]
pub mod vault;

pub use reference::{KvRef, Reference};
pub use secret::{read_secret_file, Secret, SecretDir, SecretRef, VaultKvSpec};
pub use types::{ConnType, FieldDef, Variant};

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Why a connection could not be had.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnError {
    /// no file for this name in any directory searched
    NotFound { ty: String, name: String, searched: Vec<PathBuf> },
    /// a secret written inline — refused, by name
    Inline { at: String, field: String },
    /// a secret file others may read
    Loose { path: PathBuf, mode: u32 },
    /// a secret variable not set (or empty)
    MissingEnv { var: String },
    /// a secret store this build cannot reach yet
    Unsupported(String),
    /// a malformed name, file or reference
    Invalid(String),
}

impl std::fmt::Display for ConnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConnError::NotFound { ty, name, searched } => write!(
                f,
                "no connection {ty}/{name} — searched {}",
                searched.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(", ")
            ),
            ConnError::Inline { at, field } => write!(
                f,
                "{at}: `{field}` is a secret written inline — refused; reference it: `{base}_file` (mode 0600), `{base}_env` or `{base}_ref`",
                base = field.rsplit('.').next().unwrap_or(field)
            ),
            ConnError::Loose { path, mode } => write!(
                f,
                "{}: mode {mode:04o} — a secret file is readable by its owner only (chmod 600); refused",
                path.display()
            ),
            ConnError::MissingEnv { var } => write!(f, "the secret variable {var} is not set"),
            ConnError::Unsupported(m) => write!(f, "{m}"),
            ConnError::Invalid(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for ConnError {}

/// Where a connection was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnScope {
    Local,
    Shared,
    Legacy,
}

impl ConnScope {
    pub fn as_str(self) -> &'static str {
        match self {
            ConnScope::Local => "local",
            ConnScope::Shared => "shared",
            ConnScope::Legacy => "legacy",
        }
    }
}

/// A resolved connection: its plain fields and its secret references.
/// Nothing in it is a secret value — [`Connection::secret`] reads one.
#[derive(Debug, Clone)]
pub struct Connection {
    pub ty: String,
    pub name: String,
    pub path: PathBuf,
    pub scope: ConnScope,
    /// the variant (`rfc`, `cloud`) when the type has variants
    pub variant: Option<String>,
    /// every non-secret field, dotted (`rfc.ashost`)
    pub fields: BTreeMap<String, serde_yaml::Value>,
    /// per secret field, how it is referenced
    pub secrets: BTreeMap<String, SecretRef>,
}

impl Connection {
    pub fn field(&self, key: &str) -> Option<&serde_yaml::Value> {
        self.fields.get(key)
    }
    pub fn str_field(&self, key: &str) -> Option<&str> {
        self.fields.get(key).and_then(|v| v.as_str())
    }
    /// Read one secret by its field name (`password`).
    pub fn secret(&self, field: &str) -> Result<Secret, ConnError> {
        match self.secrets.get(field) {
            Some(r) => r.read(),
            None => Err(ConnError::Invalid(format!(
                "{}/{}: no reference for the secret `{field}` ({field}_file · {field}_env · {field}_ref)",
                self.ty, self.name
            ))),
        }
    }
}

/// THE SECRET-LIKE NAMES: a key whose last part is one of these (or ends
/// in one) carries a secret — written inline it is refused. `<x>_file`,
/// `<x>_env` and `<x>_ref` are references, never secrets.
const SECRET_WORDS: &[&str] = &[
    "password", "passwd", "pwd", "secret", "token", "api_key", "apikey", "secret_key", "private_key",
    "passphrase", "client_secret", "hmac_secret", "x509cert", "mysapsso2",
];

/// Is `key` (a field, or an environment variable name) a secret when it
/// carries a value inline?
pub fn is_secret_like(key: &str) -> bool {
    let k = key.rsplit('.').next().unwrap_or(key).to_ascii_lowercase().replace('-', "_");
    if ref_suffix(&k).is_some() {
        return false;
    }
    SECRET_WORDS.iter().any(|w| k == *w || k.ends_with(&format!("_{w}")))
}

fn ref_suffix(k: &str) -> Option<(&str, &'static str)> {
    for s in ["_file", "_env", "_ref"] {
        if let Some(b) = k.strip_suffix(s) {
            if !b.is_empty() {
                return Some((b, s));
            }
        }
    }
    None
}

/// A card step's environment that carries a secret or a connection's
/// secret is refused by name (generalising sapi destination.rs): the step
/// names a connection, the engine resolves it.
pub fn refuse_secret_env<'a>(keys: impl IntoIterator<Item = &'a str>) -> Result<(), ConnError> {
    for k in keys {
        if is_secret_like(k) {
            return Err(ConnError::Inline { at: "the step's env".into(), field: k.to_string() });
        }
    }
    Ok(())
}

/// A connection or type name: letters, digits, `-`, `_`, `.` — never a path.
pub fn valid_name(n: &str) -> bool {
    !n.is_empty()
        && n != "."
        && n != ".."
        && !n.starts_with('.')
        && n.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// The connection's NAME by the fleet rule flag > env > profile > default:
/// the `--connection` flag, else the card step's `connection:` (or the
/// family's legacy key, e.g. `SAP_DESTINATION`), else `AO_CONNECTION_<TYPE>`,
/// else `default`.
pub fn select_name(flag: Option<&str>, step: Option<&str>, ty: &str) -> String {
    let nonempty = |s: Option<&str>| s.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    nonempty(flag)
        .or_else(|| nonempty(step))
        .or_else(|| nonempty(std::env::var(env_key(ty)).ok().as_deref()))
        .unwrap_or_else(|| "default".into())
}

/// `AO_CONNECTION_<TYPE>`: upper case, `-` → `_`.
pub fn env_key(ty: &str) -> String {
    format!("AO_CONNECTION_{}", ty.to_ascii_uppercase().replace('-', "_"))
}

/// Finds connections at an installation.
#[derive(Debug, Clone)]
pub struct Resolver {
    pub home: PathBuf,
    /// the asking family: its local connections are found first
    pub family: Option<String>,
    /// the shared directory (`$AO_HOME/config/connections`, or
    /// `AO_CONNECTIONS_DIR`)
    pub shared: PathBuf,
}

impl Resolver {
    pub fn new(home: impl Into<PathBuf>, family: Option<&str>) -> Resolver {
        let home = home.into();
        let shared = home.join("config").join("connections");
        Resolver { home, family: family.map(str::to_string), shared }
    }

    /// From the environment: `AO_HOME` (required), `AO_CONNECTIONS_DIR`.
    pub fn from_env(family: Option<&str>) -> Result<Resolver, ConnError> {
        let home = fndn_prim::place::home_given(&|k| std::env::var(k).ok()).map(|p| p.to_string_lossy().into_owned())
            .ok_or_else(|| ConnError::Invalid("AO_HOME is not set — the `aoex` dispatcher sets it from $AO_HOME/config/ao.env".into()))?;
        let mut r = Resolver::new(home, family);
        if let Some(d) = std::env::var_os("AO_CONNECTIONS_DIR").filter(|d| !d.is_empty()) {
            r.shared = PathBuf::from(d);
        }
        Ok(r)
    }

    fn local_dir(&self) -> Option<PathBuf> {
        self.family.as_ref().map(|f| self.home.join("config").join(f).join("connections"))
    }

    /// The directories searched for `<type>/<name>`, in order, with scope.
    pub fn search(&self, ty: &ConnType) -> Vec<(PathBuf, ConnScope)> {
        let mut v = Vec::new();
        if let Some(l) = self.local_dir() {
            v.push((l.join(&ty.ty), ConnScope::Local));
        }
        v.push((self.shared.join(&ty.ty), ConnScope::Shared));
        for d in &ty.legacy_dirs {
            if let Some(p) = expand(d, &self.home) {
                v.push((p, ConnScope::Legacy));
            }
        }
        v
    }

    /// Resolve `<type>/<name>`: found, read, checked (no inline secret).
    pub fn resolve(&self, ty: &ConnType, name: &str) -> Result<Connection, ConnError> {
        if !valid_name(name) {
            return Err(ConnError::Invalid(format!("`{name}` is not a connection name (letters, digits, - _ .)")));
        }
        let mut searched = Vec::new();
        for (dir, scope) in self.search(ty) {
            for ext in ["yaml", "yml"] {
                let f = dir.join(format!("{name}.{ext}"));
                if f.is_file() {
                    let text = std::fs::read_to_string(&f).map_err(|e| ConnError::Invalid(format!("{}: {e}", f.display())))?;
                    return ty.instance(name, &f, scope, &text);
                }
            }
            searched.push(dir);
        }
        Err(ConnError::NotFound { ty: ty.ty.clone(), name: name.to_string(), searched })
    }

    /// Every connection of these types: (type, name, scope, path). A name
    /// found in an earlier directory hides the same name in a later one.
    pub fn list(&self, types: &[&ConnType]) -> Vec<(String, String, ConnScope, PathBuf)> {
        let mut out = Vec::new();
        for ty in types {
            let mut seen = std::collections::BTreeSet::new();
            for (dir, scope) in self.search(ty) {
                let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
                    .map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).collect())
                    .unwrap_or_default();
                files.sort();
                for f in files {
                    if !f.extension().is_some_and(|x| x == "yaml" || x == "yml") {
                        continue;
                    }
                    let Some(n) = f.file_stem().and_then(|s| s.to_str()) else { continue };
                    if seen.insert(n.to_string()) {
                        out.push((ty.ty.clone(), n.to_string(), scope, f.clone()));
                    }
                }
            }
        }
        out
    }
}

/// `$VAR` / `${VAR}` expansion of a legacy directory; `$AO_HOME` falls back
/// to the resolver's home; an unset variable drops the directory.
fn expand(d: &str, home: &Path) -> Option<PathBuf> {
    let mut out = String::new();
    let mut rest = d;
    while let Some(i) = rest.find('$') {
        out.push_str(&rest[..i]);
        let r = &rest[i + 1..];
        let (name, after) = if let Some(r) = r.strip_prefix('{') {
            let e = r.find('}')?;
            (&r[..e], &r[e + 1..])
        } else {
            let e = r.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(r.len());
            (&r[..e], &r[e..])
        };
        let v = match std::env::var(name).ok().filter(|v| !v.is_empty()) {
            Some(v) => v,
            None if name == "AO_HOME" => home.display().to_string(),
            None => return None,
        };
        out.push_str(&v);
        rest = after;
    }
    out.push_str(rest);
    Some(PathBuf::from(out))
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod prim_roots_diff;
