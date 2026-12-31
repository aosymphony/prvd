//! A PROVIDER INSTANCE: the form an estate USES for one provider — a
//! container AO runs on a vcft platform, a VM AO runs on a vvft platform,
//! or an external system reached through its endpoint and a connection.
//!
//! It is the operator's file, beside the provider's other customization
//! (`settings.yaml`, `files/`, `hooks/`), which an AO update never touches:
//!
//! * the estate's: `$AO_HOME/config/providers/<p>/instance.yaml`,
//! * one family's: `$AO_HOME/config/<family>/providers/<p>/instance.yaml`
//!   (it wins for that family).
//!
//! No instance file = the provider is external and nothing is recorded
//! about it. A secret is never in it: `credentials` is a reference.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{is_kebab, Form};

/// The instance file's name in a provider's customization directory.
pub const INSTANCE_FILE: &str = "instance.yaml";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InstanceScope {
    /// `$AO_HOME/config/providers/<p>/` — every family's
    Estate,
    /// `$AO_HOME/config/<family>/providers/<p>/` — that family's
    Family,
}

impl InstanceScope {
    pub fn as_str(self) -> &'static str {
        match self {
            InstanceScope::Estate => "estate",
            InstanceScope::Family => "family",
        }
    }
}

/// One instance file found: its scope, its family (a family's own), the
/// file, and the instance — or why it does not read.
pub type Found = (InstanceScope, Option<String>, PathBuf, Result<Instance, String>);

/// When and by whom.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stamp {
    pub at: String,
    pub by: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct InstanceHealth {
    /// ok · failed · unknown
    pub status: String,
    pub at: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub detail: String,
}

/// An image an instance ran healthy, and since when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageRun {
    pub image: String,
    /// empty: it ran before images were kept
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub at: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub by: String,
}

/// The images an instance keeps in mind.
pub const IMAGES_KEPT: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Instance {
    pub provider: String,
    /// the form in use
    pub form: Form,
    /// container · vm: the vcft / vvft platform it runs on (its URI or name)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
    /// container · vm: the container or VM (`<platform>/<name>`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// container · vm: the family whose recipe ran
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    /// container · vm: the recipe, relative to that family's root
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipe: Option<String>,
    /// how the system is reached
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    /// external: the connection `<type>/<name>` that reaches it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection: Option<String>,
    /// external, with no connection type: the reference its credentials are
    /// read by (`env:NAME`, `file:/path`, `vault:…`) — never a secret
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credentials: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<InstanceHealth>,
    /// provisioned (container · vm) or connected (external): when, by whom
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provisioned: Option<Stamp>,
    /// container: the images it ran, the oldest first; the last one runs now
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<ImageRun>,
    /// the last `set instance`: when, by whom
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed: Option<Stamp>,
}

impl Instance {
    pub fn new(provider: &str, form: Form) -> Instance {
        Instance {
            provider: provider.to_string(),
            form,
            platform: None,
            target: None,
            family: None,
            recipe: None,
            endpoint: None,
            connection: None,
            credentials: None,
            health: None,
            provisioned: None,
            images: Vec::new(),
            changed: None,
        }
    }

    /// The image that ran before the one that runs now.
    pub fn previous_image(&self) -> Option<&str> {
        let now = &self.images.last()?.image;
        self.images.iter().rev().map(|r| &r.image).find(|i| *i != now).map(String::as_str)
    }

    /// Keep that `to` runs now, after `from`.
    pub fn runs(&mut self, from: &str, to: &str, stamp: &Stamp) {
        if !from.is_empty() && self.images.last().is_none_or(|l| l.image != from) {
            self.images.push(ImageRun { image: from.into(), at: String::new(), by: String::new() });
        }
        if !to.is_empty() && self.images.last().is_none_or(|l| l.image != to) {
            self.images.push(ImageRun { image: to.into(), at: stamp.at.clone(), by: stamp.by.clone() });
        }
        let over = self.images.len().saturating_sub(IMAGES_KEPT);
        self.images.drain(..over);
    }

    /// What the form needs and refuses, as messages (empty = sound).
    pub fn validate(&self) -> Vec<String> {
        let mut f = Vec::new();
        if !is_kebab(&self.provider) {
            f.push(format!("provider `{}` is not a provider id", self.provider));
        }
        let none = |o: &Option<String>| o.as_deref().is_none_or(|s| s.trim().is_empty());
        match self.form {
            Form::Container | Form::Vm => {
                let fam = self.form.runs_on().unwrap_or("");
                if none(&self.platform) {
                    f.push(format!("form {}: `platform` is required — the {fam} platform it runs on (aoex {fam} list platforms)", self.form.as_str()));
                }
                if !none(&self.connection) || !none(&self.credentials) {
                    f.push(format!("form {}: `connection` and `credentials` belong to an external system", self.form.as_str()));
                }
            }
            Form::External => {
                if !none(&self.platform) || !none(&self.target) {
                    f.push("form external: `platform` and `target` belong to a container or a VM — AO does not run an external system".to_string());
                }
                if none(&self.endpoint) && none(&self.connection) {
                    f.push("form external: `endpoint` or `connection` is required — how the system is reached".to_string());
                }
            }
        }
        if let Some(c) = self.connection.as_deref().filter(|c| !c.trim().is_empty()) {
            let ok = c.split_once('/').is_some_and(|(t, n)| is_kebab(t) && !n.is_empty() && !n.contains('/'));
            if !ok {
                f.push(format!("connection `{c}` is not <type>/<name> (keycloak/main)"));
            }
        }
        if let Some(c) = self.credentials.as_deref().filter(|c| !c.trim().is_empty()) {
            if !is_reference(c) {
                f.push("credentials: a reference (env:NAME, file:/path, vault:<connection>/<path>#<field>) — never the secret".to_string());
            }
        }
        f
    }

    /// The directory of a provider's customization in a scope.
    pub fn dir(home: &Path, scope: InstanceScope, family: Option<&str>, provider: &str) -> PathBuf {
        match (scope, family) {
            (InstanceScope::Family, Some(f)) => home.join("config").join(f).join("providers").join(provider),
            _ => home.join("config").join("providers").join(provider),
        }
    }

    pub fn file(home: &Path, scope: InstanceScope, family: Option<&str>, provider: &str) -> PathBuf {
        Instance::dir(home, scope, family, provider).join(INSTANCE_FILE)
    }

    /// Read one instance file; `provider` is the directory's name, which
    /// the file must carry.
    pub fn read(file: &Path, provider: &str) -> Result<Instance, String> {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let i: Instance = serde_yaml::from_str(&text).map_err(|e| format!("{}: not a provider instance: {e}", file.display()))?;
        if i.provider != provider {
            return Err(format!("{}: it is in the directory of `{provider}` but names provider `{}`", file.display(), i.provider));
        }
        Ok(i)
    }

    /// The instance that applies: the family's own, else the estate's.
    pub fn find(home: &Path, family: Option<&str>, provider: &str) -> Result<Option<(Instance, InstanceScope, PathBuf)>, String> {
        let mut places = Vec::new();
        if let Some(f) = family {
            places.push((InstanceScope::Family, Instance::file(home, InstanceScope::Family, Some(f), provider)));
        }
        places.push((InstanceScope::Estate, Instance::file(home, InstanceScope::Estate, None, provider)));
        for (scope, file) in places {
            if file.is_file() {
                return Instance::read(&file, provider).map(|i| Some((i, scope, file)));
            }
        }
        Ok(None)
    }

    /// Every instance file of the installation: the estate's, then each
    /// family's — (scope, family, file, the instance or why it does not read).
    pub fn all(home: &Path) -> Vec<Found> {
        let mut out = Vec::new();
        let config = home.join("config");
        let mut scan = |dir: PathBuf, scope: InstanceScope, family: Option<String>| {
            for p in sorted_dirs(&dir) {
                let file = p.join(INSTANCE_FILE);
                let Some(name) = p.file_name().and_then(|n| n.to_str()) else { continue };
                if file.is_file() {
                    out.push((scope, family.clone(), file.clone(), Instance::read(&file, name)));
                }
            }
        };
        scan(config.join("providers"), InstanceScope::Estate, None);
        for fam in sorted_dirs(&config) {
            let Some(name) = fam.file_name().and_then(|n| n.to_str()).map(str::to_string) else { continue };
            if name == "providers" || !is_kebab(&name) {
                continue;
            }
            scan(fam.join("providers"), InstanceScope::Family, Some(name));
        }
        out
    }

    /// Write the file (its directory made, the write atomic, mode 0640).
    pub fn write(&self, file: &Path) -> Result<(), String> {
        let problems = self.validate();
        if !problems.is_empty() {
            return Err(problems.join("; "));
        }
        let dir = file.parent().ok_or_else(|| format!("{}: no directory", file.display()))?;
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let body = serde_yaml::to_string(self).map_err(|e| e.to_string())?;
        let text = format!("# The form this estate uses for provider {} — written by `aoex prvd set instance | provision | connect | add provider`.\n# A secret is never here: credentials are a reference.\n{body}", self.provider);
        fndn_prim::durable::atomic_write(file, text.as_ref(), 0o666).map_err(|e| format!("{}: {e}", file.display()))
    }
}

/// Is it a secret reference (`env:NAME`, `file:/path`, `vault:…`) — the
/// shapes prvd-conn reads?
pub fn is_reference(s: &str) -> bool {
    match s.split_once(':') {
        Some(("env", n)) => !n.is_empty() && n.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_'),
        Some(("file", p)) => p.starts_with('/'),
        Some(("vault", r)) => r.contains('/') && r.contains('#'),
        _ => false,
    }
}

fn sorted_dirs(d: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(d).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
    v.sort();
    v
}
