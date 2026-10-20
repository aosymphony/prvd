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
    /// (`keyfile:<path>`, `vault-kv:addr=…;path=…;field=…`, `vault-transit:…`)
    Ref(String),
}

impl SecretRef {
    /// From a reference form (`_file` · `_env` · `_ref`) and its value; a
    /// relative file is relative to the connection's directory.
    pub fn from_form(suffix: &str, value: &str, dir: &Path) -> Result<SecretRef, ConnError> {
        let v = value.trim();
        if v.is_empty() {
            return Err(ConnError::Invalid(format!("an empty secret reference ({suffix})")));
        }
        match suffix {
            "_file" => {
                let p = PathBuf::from(v);
                Ok(SecretRef::File(if p.is_absolute() { p } else { dir.join(p) }))
            }
            "_env" => {
                if !v.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || v.starts_with(|c: char| c.is_ascii_digit()) {
                    return Err(ConnError::Invalid(format!("`{v}` is not an environment variable name")));
                }
                Ok(SecretRef::Env(v.to_string()))
            }
            "_ref" => {
                let scheme = v.split_once(':').map(|(s, _)| s).unwrap_or("");
                if !["keyfile", "vault-kv", "vault-transit"].contains(&scheme) {
                    return Err(ConnError::Invalid(format!("secret reference `{v}`: the scheme is keyfile: · vault-kv: · vault-transit:")));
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
            SecretRef::Ref(r) => r.split(';').filter(|p| !p.contains("token")).collect::<Vec<_>>().join(";"),
        }
    }

    /// Read the secret.
    pub fn read(&self) -> Result<Secret, ConnError> {
        match self {
            SecretRef::File(p) => read_secret_file(p),
            SecretRef::Env(v) => std::env::var(v)
                .ok()
                .filter(|s| !s.is_empty())
                .map(Secret::new)
                .ok_or_else(|| ConnError::MissingEnv { var: v.clone() }),
            SecretRef::Ref(r) => {
                let (scheme, rest) = r.split_once(':').unwrap_or((r.as_str(), ""));
                if scheme == "keyfile" {
                    let path = rest.strip_prefix("path=").unwrap_or(rest);
                    return read_secret_file(Path::new(path));
                }
                Err(ConnError::Unsupported(format!(
                    "the secret store `{scheme}:` has no resolver in this build yet (planned: fndn's ProviderSpec) — reference the secret by _file or _env"
                )))
            }
        }
    }

    /// Can it be read now? (the check of `connections check`: the file's
    /// mode, the variable's presence) — the value is dropped at once.
    pub fn probe(&self) -> Result<(), ConnError> {
        self.read().map(drop)
    }
}

/// Read a secret file: a regular file, mode 0600 or stricter (a looser one
/// is refused), one trailing newline stripped.
pub fn read_secret_file(p: &Path) -> Result<Secret, ConnError> {
    let m = std::fs::metadata(p).map_err(|e| ConnError::Invalid(format!("{}: {e}", p.display())))?;
    if !m.is_file() {
        return Err(ConnError::Invalid(format!("{}: not a file", p.display())));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = m.permissions().mode() & 0o7777;
        if mode & 0o077 != 0 {
            return Err(ConnError::Loose { path: p.to_path_buf(), mode });
        }
    }
    let mut s = std::fs::read_to_string(p).map_err(|e| ConnError::Invalid(format!("{}: {e}", p.display())))?;
    if s.ends_with('\n') {
        s.pop();
        if s.ends_with('\r') {
            s.pop();
        }
    }
    Ok(Secret::new(s))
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
