//! A DELIVERY RECIPE: what AO runs to provide a provider as a container
//! (through vcft) or as a VM (through vvft) — the file a part's
//! `delivery.<form>.recipe` names, kept in the family that needs the
//! provider (`specs/provision/<provider>.<form>.yaml`). sdlc executes it;
//! this module is its schema and its checks (`aoex prvd check`).
//!
//! A value may hold placeholders `{word}`: a setting of the recipe
//! (`settings:`), or one of the built-in words ([`BUILTIN_WORDS`]) — the
//! instance's name, the estate's data and config roots. The operator sets a
//! setting without editing the recipe: `$AO_HOME/config/providers/<p>/
//! settings.yaml` (the estate), `$AO_HOME/config/<family>/providers/<p>/
//! settings.yaml` (one family), `AO_PROVIDER_<P>_<S>`, `--set`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{is_kebab, Finding, Form};

/// The words a recipe may use without declaring them: `{name}` the
/// instance's name, `{data}` the provider's data directory under $AO_DATA,
/// `{config}` its customization directory under $AO_HOME/config, `{platform}`
/// the platform it runs on.
pub const BUILTIN_WORDS: &[&str] = &["name", "data", "config", "platform"];

/// The health check kinds.
pub const HEALTH_KINDS: &[&str] = &["tcp", "http", "exec", "none"];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Recipe {
    /// the provider id the recipe provides
    pub recipe: String,
    /// container | vm
    #[serde(skip_serializing_if = "Option::is_none")]
    pub form: Option<Form>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub what: Option<String>,
    /// the instance's default name (the container, the VM); not set =
    /// `ao-<provider>`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// container: the OCI image reference, pinned (a tag or a digest — never
    /// `latest`); vm: the OS image (`vmimage://{platform}/<pool>/<name>`)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// container: the command the image runs, as a shell line (an image
    /// whose entrypoint runs what it is given); not set = the image's own
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// container: the arguments of the image's own entrypoint, as words (an
    /// image whose entrypoint is its program); not with `command`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub args: Option<String>,
    /// container: published ports `[<address>:]<host-port>:<container-port>
    /// [/tcp|udp]`; vm: the guest's ports the provider answers on
    /// (`<port>[/tcp|udp]`)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ports: Vec<String>,
    /// container: mounts `<volume-or-path>:<path-inside>[:options]`
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub volumes: Vec<String>,
    /// container: environment variables (never a secret — `secrets:`)
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
    /// container: secrets handed over as a private file mounted read-only
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub secrets: BTreeMap<String, SecretFile>,
    /// the CPU count (container: a limit)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpus: Option<f64>,
    /// the memory with its unit (`512MiB`, `4GiB`)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory: Option<String>,
    /// vm: the disks `<pool>:<size>[:<bus>]`
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub disks: Vec<String>,
    /// vm: the network interfaces `<network>[:<model>]`
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub nics: Vec<String>,
    /// vm: the guest's first boot — a `#cloud-config` file of the family
    /// (relative to its root) that installs and starts the product
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cloud_init: Option<String>,
    /// the settings an operator may change, each with its default
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub settings: BTreeMap<String, Setting>,
    /// is it up? — checked after the start, and by `show instance --probe`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub health: Option<Health>,
    /// how the provided system is reached (`http://127.0.0.1:{port}`) —
    /// recorded with the instance
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Setting {
    /// the value when the operator sets none
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    pub what: String,
}

/// A secret of a container: a private file (0600) of the estate, mounted
/// read-only at `path`, its place told to the product by `env` (the
/// `…_FILE` variable the image reads). Made once when the operator names
/// none (`--secret <name>=file:/path`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SecretFile {
    /// the variable that names the file inside (`POSTGRES_PASSWORD_FILE`)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub env: Option<String>,
    /// where the file is mounted inside (`/run/secrets/password`)
    pub path: String,
    /// the file's text where the product reads more than the bare secret
    /// (a configuration file): `{secret}` is the secret made; not set = the
    /// secret alone
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template: Option<String>,
    pub what: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Health {
    /// tcp (the port accepts a connection) · http (GET answers below 400,
    /// or `expect`) · exec (a command inside the container exits 0) · none
    pub kind: String,
    /// tcp · http: the address checked; not set = 127.0.0.1
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// tcp · http: the port (a number or a placeholder)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<String>,
    /// http: the path (`/health`)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// http: `https` instead of `http`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scheme: Option<String>,
    /// http: the status expected; not set = any below 400
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expect: Option<u16>,
    /// exec: the command, as a shell line
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// how long it may take to come up, in seconds; not set = 120
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timeout: Option<u64>,
}

const RECIPE_KEYS: &[&str] = &[
    "recipe", "form", "what", "name", "image", "command", "args", "ports", "volumes", "env", "secrets", "cpus", "memory", "disks", "nics", "cloud_init",
    "settings", "health", "endpoint",
];
const CONTAINER_ONLY: &[&str] = &["command", "args", "volumes", "env", "secrets"];
const VM_ONLY: &[&str] = &["disks", "nics", "cloud_init"];

/// The placeholders `{word}` of a value.
pub fn placeholders(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(i) = rest.find('{') {
        let Some(j) = rest[i + 1..].find('}') else { break };
        let w = &rest[i + 1..i + 1 + j];
        if !w.is_empty() && w.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-' || c == b'_') {
            out.push(w.to_string());
        }
        rest = &rest[i + 1 + j + 1..];
    }
    out
}

/// A value with its placeholders replaced; a word `words` does not know is
/// left as written.
pub fn fill(s: &str, words: &BTreeMap<String, String>) -> String {
    let mut out = s.to_string();
    for w in placeholders(s) {
        if let Some(v) = words.get(&w) {
            out = out.replace(&format!("{{{w}}}"), v);
        }
    }
    out
}

impl Recipe {
    /// Parse and validate a recipe file. `provider` and `form` are what the
    /// part that names it expects.
    pub fn load(text: &str, at: &str, provider: Option<&str>, form: Option<Form>) -> (Option<Recipe>, Vec<Finding>) {
        let mut out = Vec::new();
        let raw: serde_yaml::Value = match serde_yaml::from_str(text) {
            Ok(v) => v,
            Err(e) => return (None, vec![Finding::error(at, format!("not YAML: {e}"))]),
        };
        let Some(m) = raw.as_mapping() else {
            return (None, vec![Finding::error(at, "a delivery recipe is a mapping")]);
        };
        for k in m.keys().filter_map(|k| k.as_str()) {
            if !RECIPE_KEYS.contains(&k) {
                out.push(Finding::error(at, format!("unknown key `{k}` (known: {})", RECIPE_KEYS.join(", "))));
            }
        }
        let r: Recipe = match serde_yaml::from_value(textual(raw.clone())) {
            Ok(r) => r,
            Err(e) => {
                out.push(Finding::error(at, format!("not a delivery recipe: {e}")));
                return (None, out);
            }
        };
        let keys: Vec<&str> = m.keys().filter_map(|k| k.as_str()).collect();
        out.extend(r.validate(at, provider, form, &keys));
        (Some(r), out)
    }

    /// The instance's default name.
    pub fn default_name(&self) -> String {
        self.name.clone().unwrap_or_else(|| format!("ao-{}", self.recipe))
    }

    /// Every value that may hold a placeholder, with where it stands.
    fn values(&self) -> Vec<(String, &str)> {
        let mut v: Vec<(String, &str)> = Vec::new();
        for (k, s) in [("image", &self.image), ("command", &self.command), ("args", &self.args), ("endpoint", &self.endpoint), ("memory", &self.memory), ("cloud_init", &self.cloud_init)] {
            if let Some(s) = s {
                v.push((k.to_string(), s.as_str()));
            }
        }
        for (k, list) in [("ports", &self.ports), ("volumes", &self.volumes), ("disks", &self.disks), ("nics", &self.nics)] {
            for s in list {
                v.push((k.to_string(), s.as_str()));
            }
        }
        for (k, s) in &self.env {
            v.push((format!("env.{k}"), s.as_str()));
        }
        if let Some(h) = &self.health {
            for (k, s) in [("health.host", &h.host), ("health.port", &h.port), ("health.path", &h.path), ("health.command", &h.command)] {
                if let Some(s) = s {
                    v.push((k.to_string(), s.as_str()));
                }
            }
        }
        v
    }

    fn validate(&self, at: &str, provider: Option<&str>, form: Option<Form>, keys: &[&str]) -> Vec<Finding> {
        let mut f = Vec::new();
        let mut err = |m: String| f.push(Finding::error(at, m));
        if !is_kebab(&self.recipe) {
            err(format!("recipe `{}` is not a provider id (lowercase kebab)", self.recipe));
        }
        if let Some(p) = provider {
            if p != self.recipe {
                err(format!("the part of provider `{p}` names it, but it is the recipe of `{}`", self.recipe));
            }
        }
        let own = match self.form {
            Some(Form::External) => {
                err("form external has no recipe — AO does not run an external system".into());
                None
            }
            Some(x) => Some(x),
            None => {
                err("`form` is required: container or vm".into());
                None
            }
        };
        if let (Some(want), Some(own)) = (form, own) {
            if want != own {
                err(format!("delivery.{} names it, but its form is {}", want.as_str(), own.as_str()));
            }
        }
        match self.image.as_deref().map(str::trim) {
            None | Some("") => err("`image` is required — the OCI image (container) or the OS image (vm) AO starts it from".into()),
            Some(i) if own == Some(Form::Container) => {
                let tail = i.rsplit('/').next().unwrap_or(i);
                let pinned = i.contains("@sha256:") || tail.split_once(':').is_some_and(|(_, t)| !t.is_empty() && t != "latest") || !placeholders(i).is_empty();
                if !pinned {
                    err(format!("image `{i}` is not pinned — name a tag or a digest, never `latest` (an update is taken on purpose)"));
                }
            }
            Some(_) => {}
        }
        let foreign: &[&str] = match own {
            Some(Form::Container) => VM_ONLY,
            Some(Form::Vm) => CONTAINER_ONLY,
            _ => &[],
        };
        for k in keys.iter().filter(|k| foreign.contains(k)) {
            err(format!("`{k}` does not belong to a {} recipe", own.map(Form::as_str).unwrap_or("")));
        }
        if self.command.as_deref().is_some_and(|c| !c.trim().is_empty()) && self.args.as_deref().is_some_and(|a| !a.trim().is_empty()) {
            err("`command` (a shell line) and `args` (the entrypoint's arguments) — one of them".into());
        }
        if let Some(n) = &self.name {
            if !is_kebab(n) {
                err(format!("name `{n}` is not a lowercase kebab name"));
            }
        }
        if self.cpus.is_some_and(|c| c <= 0.0) {
            err("cpus: a positive number".into());
        }
        for (k, s) in &self.settings {
            if !is_word(k) {
                err(format!("setting `{k}` is not a word (lowercase letters, digits, `-`, `_`)"));
            }
            if BUILTIN_WORDS.contains(&k.as_str()) {
                err(format!("setting `{k}` is a built-in word ({})", BUILTIN_WORDS.join(", ")));
            }
            if s.what.trim().is_empty() {
                err(format!("setting `{k}`: `what` (what it sets) is required"));
            }
        }
        for (k, s) in &self.secrets {
            if !is_word(k) {
                err(format!("secret `{k}` is not a word (lowercase letters, digits, `-`, `_`)"));
            }
            if !s.path.starts_with('/') {
                err(format!("secret `{k}`: `path` is where its file is mounted inside (an absolute path)"));
            }
            if s.what.trim().is_empty() {
                err(format!("secret `{k}`: `what` (what it is) is required"));
            }
            if s.template.as_deref().is_some_and(|t| !t.contains("{secret}")) {
                err(format!("secret `{k}`: `template` holds no `{{secret}}` — where the secret stands in the file"));
            }
        }
        for (k, v) in &self.env {
            let name = k.to_ascii_uppercase();
            if ["PASSWORD", "SECRET", "TOKEN", "PRIVATE_KEY"].iter().any(|w| name.contains(w)) && !name.ends_with("_FILE") && placeholders(v).is_empty() && !v.is_empty() {
                err(format!("env.{k}: a secret is never written into a recipe — declare it under `secrets:` (a private file, `{k}_FILE`)"));
            }
        }
        for (place, v) in self.values() {
            for w in placeholders(v) {
                if !BUILTIN_WORDS.contains(&w.as_str()) && !self.settings.contains_key(&w) {
                    err(format!("{place}: `{{{w}}}` is no setting of the recipe and no built-in word ({})", BUILTIN_WORDS.join(", ")));
                }
            }
        }
        match &self.health {
            None => err("`health` is required — how AO sees that it is up (kind: tcp | http | exec, or none)".into()),
            Some(h) => {
                if !HEALTH_KINDS.contains(&h.kind.as_str()) {
                    err(format!("health.kind `{}` is not one of {}", h.kind, HEALTH_KINDS.join(" · ")));
                }
                match h.kind.as_str() {
                    "tcp" | "http" if h.port.as_deref().is_none_or(|p| p.trim().is_empty()) => err(format!("health: kind {} needs `port`", h.kind)),
                    "exec" if h.command.as_deref().is_none_or(|c| c.trim().is_empty()) => err("health: kind exec needs `command`".into()),
                    "exec" if own == Some(Form::Vm) => err("health: kind exec is a container's (a command inside it) — a VM is checked by tcp or http".into()),
                    _ => {}
                }
                if h.timeout == Some(0) {
                    err("health.timeout: seconds, at least 1".into());
                }
            }
        }
        f
    }
}

/// A scalar written as a number or a boolean where a text is meant (a
/// setting's default `5432`, a port, an env value) is its text.
fn textual(mut raw: serde_yaml::Value) -> serde_yaml::Value {
    use serde_yaml::Value as V;
    fn text(v: &mut V) {
        if let V::Number(_) | V::Bool(_) = v {
            *v = V::String(serde_yaml::to_string(v).unwrap_or_default().trim().to_string());
        }
    }
    if let Some(m) = raw.as_mapping_mut() {
        if let Some(V::Mapping(s)) = m.get_mut("settings") {
            for (_, d) in s.iter_mut() {
                if let Some(x) = d.as_mapping_mut().and_then(|d| d.get_mut("default")) {
                    text(x);
                }
            }
        }
        if let Some(V::Mapping(e)) = m.get_mut("env") {
            e.iter_mut().for_each(|(_, v)| text(v));
        }
        for k in ["ports", "volumes", "disks", "nics"] {
            if let Some(V::Sequence(s)) = m.get_mut(k) {
                s.iter_mut().for_each(text);
            }
        }
        if let Some(V::Mapping(h)) = m.get_mut("health") {
            if let Some(p) = h.get_mut("port") {
                text(p);
            }
        }
    }
    raw
}

fn is_word(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty() && b[0].is_ascii_lowercase() && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-' || *c == b'_')
}
