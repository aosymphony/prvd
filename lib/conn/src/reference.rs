//! A SECRET'S REFERENCE AS ONE WORD (gap D5, 2026-10-30) — the form an
//! object outside a connection file holds (wfen's credential objects,
//! ao-disc's probe credentials): `env:NAME` (a variable of the engine's or
//! service's environment), `file:/path` (a file of mode 0600 or stricter),
//! `vault:<connection>/<path>#<field>` (a field of a HashiCorp Vault KV v2
//! secret, read through the `vault` connection `<connection>`).
//!
//! [`Reference::target`] says where it points — never the secret.

use std::path::PathBuf;

use crate::ConnError;

/// The reference form `vault:<connection>/<path>#<field>` (also
/// `vault:<path>#<field>` = the connection `default`), split.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KvRef {
    pub connection: String,
    pub path: String,
    pub field: String,
}

impl KvRef {
    /// Parse what follows `vault:`.
    pub fn parse(rest: &str) -> Result<KvRef, ConnError> {
        let bad = || ConnError::Invalid(format!("`vault:{rest}` is not vault:<connection>/<path>#<field>"));
        let (left, field) = rest.trim().rsplit_once('#').ok_or_else(bad)?;
        if field.is_empty() || left.is_empty() {
            return Err(bad());
        }
        let (connection, path) = match left.split_once('/') {
            Some((c, p)) if crate::valid_name(c) && !p.is_empty() => (c.to_string(), p.trim_matches('/').to_string()),
            _ => ("default".to_string(), left.trim_matches('/').to_string()),
        };
        if path.is_empty() || path.split('/').any(|s| s.is_empty() || s == "." || s == "..") {
            return Err(bad());
        }
        Ok(KvRef { connection, path, field: field.to_string() })
    }
}

/// One secret reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reference {
    Env(String),
    File(PathBuf),
    Vault(KvRef),
}

impl Reference {
    /// `env:NAME` · `file:/abs/path` · `vault:<connection>/<path>#<field>`.
    pub fn parse(s: &str) -> Result<Reference, ConnError> {
        let s = s.trim();
        let (scheme, rest) = s.split_once(':').ok_or_else(|| ConnError::Invalid(format!("`{s}` is no secret reference — env:NAME · file:/path · vault:<connection>/<path>#<field>")))?;
        match scheme {
            "env" => {
                if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || rest.starts_with(|c: char| c.is_ascii_digit()) {
                    return Err(ConnError::Invalid(format!("`{rest}` is not an environment variable name")));
                }
                Ok(Reference::Env(rest.to_string()))
            }
            "file" => {
                let p = PathBuf::from(rest);
                if !p.is_absolute() {
                    return Err(ConnError::Invalid(format!("file:{rest} — the path is absolute")));
                }
                Ok(Reference::File(p))
            }
            "vault" => Ok(Reference::Vault(KvRef::parse(rest)?)),
            other => Err(ConnError::Invalid(format!("`{other}:` is no secret reference scheme — env: · file: · vault:"))),
        }
    }

    /// `env` · `file` · `vault`.
    pub fn scheme(&self) -> &'static str {
        match self {
            Reference::Env(_) => "env",
            Reference::File(_) => "file",
            Reference::Vault(_) => "vault",
        }
    }

    /// The reference written out again — where it points, never the secret.
    pub fn target(&self) -> String {
        match self {
            Reference::Env(v) => format!("env:{v}"),
            Reference::File(p) => format!("file:{}", p.display()),
            Reference::Vault(k) => format!("vault:{}/{}#{}", k.connection, k.path, k.field),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kv_references() {
        let r = KvRef::parse("dev/app/db#password").unwrap();
        assert_eq!((r.connection.as_str(), r.path.as_str(), r.field.as_str()), ("dev", "app/db", "password"));
        let r = KvRef::parse("app#token").unwrap();
        assert_eq!((r.connection.as_str(), r.path.as_str()), ("default", "app"));
        for bad in ["dev/app", "#x", "dev/app#", "dev/../x#f"] {
            assert!(KvRef::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_three_schemes() {
        assert_eq!(Reference::parse("env:DB_PASS").unwrap(), Reference::Env("DB_PASS".into()));
        assert_eq!(Reference::parse("file:/run/s/db").unwrap(), Reference::File("/run/s/db".into()));
        assert_eq!(Reference::parse("vault:dev/app/db#password").unwrap().target(), "vault:dev/app/db#password");
        for bad in ["DB_PASS", "env:1X", "env:A-B", "file:rel/p", "keyfile:/x", "vault:x"] {
            assert!(Reference::parse(bad).is_err(), "{bad}");
        }
    }
}
