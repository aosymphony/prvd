//! A PROVIDER'S TUNABLES (provider-concept §2.1a "settings"): what an
//! operator may tune of one provider in one family — a timeout, a default,
//! the engine `auto` picks. They are SETTINGS of the family that holds the
//! part, declared in that family's settings catalogue
//! (`<family>/specs/configs/settings.yaml`, the fleet's one format, cfgs);
//! the part names their keys:
//!
//! ```yaml
//! settings: [snap.netapp.timeout-secs, snap.netapp.default-vserver]
//! ```
//!
//! Nothing is stored here: the value of a setting lives where its catalogue
//! entry says (`store:`), read and written through cfgs. This module reads
//! the catalogue beside a part ([`of`]) and checks that every key a part
//! names is one of it ([`check`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::{Catalogue, Finding, Located};

/// One tunable of a part: the key it names and, when the family's settings
/// catalogue declares it, what the catalogue says of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tunable {
    pub key: String,
    /// the key is one of the family's settings catalogue
    pub declared: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub ty: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    /// where the value lives (`ao-env`, `cfgs` …)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub store: Option<String>,
    /// the variable of an environment setting (written, or derived from the key)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub env: Option<String>,
}

/// A settings key: `<family>.<group>.<name>` — two dots or more, each word
/// lowercase letters, digits and `-`.
pub fn is_setting_key(k: &str) -> bool {
    let words: Vec<&str> = k.split('.').collect();
    words.len() >= 3 && words.iter().all(|w| !w.is_empty() && w.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-') && !w.starts_with('-'))
}

/// The variable of an environment setting, derived from its key (cfgs:
/// `<family>.<group>.<key>` → `AO_<FAMILY>_<GROUP>_<KEY>`; the family `ao`
/// is the prefix itself).
pub fn env_of(key: &str) -> String {
    let up = key.to_ascii_uppercase().replace(['.', '-'], "_");
    match up.strip_prefix("AO_") {
        Some(rest) => format!("AO_{rest}"),
        None => format!("AO_{up}"),
    }
}

/// The tree of the family that holds a part: `<family>/` for a part shipped
/// with it and for a drop-in (`<family>/providers/<p>/provider.yaml`).
pub fn family_dir(l: &Located) -> PathBuf {
    // <family>/specs/providers/<p>.yaml and <family>/providers/<p>/provider.yaml
    // are both three levels below the family's tree
    let mut p = l.path.as_path();
    for _ in 0..3 {
        p = p.parent().unwrap_or(p);
    }
    p.to_path_buf()
}

/// The settings catalogue file of a family tree.
pub fn catalogue_file(family_dir: &Path) -> PathBuf {
    family_dir.join("specs").join("configs").join("settings.yaml")
}

/// The settings a family's catalogue declares, by key: `None` when the
/// family ships no catalogue, `Err` when the file does not read.
pub fn family_settings(family_dir: &Path) -> Result<Option<BTreeMap<String, serde_yaml::Value>>, String> {
    let file = catalogue_file(family_dir);
    let text = match std::fs::read_to_string(&file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    let v: serde_yaml::Value = serde_yaml::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut m = BTreeMap::new();
    for s in v.get("settings").and_then(|s| s.as_sequence()).into_iter().flatten() {
        if let Some(k) = s.get("key").and_then(|k| k.as_str()) {
            m.insert(k.to_string(), s.clone());
        }
    }
    Ok(Some(m))
}

fn word(v: &serde_yaml::Value, k: &str) -> Option<String> {
    match v.get(k)? {
        serde_yaml::Value::String(s) => Some(s.clone()),
        serde_yaml::Value::Bool(b) => Some(b.to_string()),
        serde_yaml::Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// The tunables of one part, each with what its family's catalogue says.
pub fn of(l: &Located) -> Vec<Tunable> {
    if l.part.settings.is_empty() {
        return Vec::new();
    }
    let cat = family_settings(&family_dir(l)).ok().flatten().unwrap_or_default();
    l.part
        .settings
        .iter()
        .map(|k| match cat.get(k) {
            Some(s) => {
                let store = word(s, "store");
                let env = word(s, "env").or_else(|| matches!(store.as_deref(), Some("ao-env" | "env-file")).then(|| env_of(k)));
                Tunable { key: k.clone(), declared: true, label: word(s, "label"), ty: word(s, "type"), default: word(s, "default"), store, env }
            }
            None => Tunable { key: k.clone(), declared: false, label: None, ty: None, default: None, store: None, env: None },
        })
        .collect()
}

/// THE CHECK: every key a part names under `settings:` is a key of the
/// settings catalogue of the family that holds the part.
pub fn check(cat: &Catalogue) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut read: BTreeMap<PathBuf, Result<Option<BTreeMap<String, serde_yaml::Value>>, String>> = BTreeMap::new();
    for l in cat.parts.iter().filter(|l| !l.part.settings.is_empty()) {
        let at = l.path.display().to_string();
        let dir = family_dir(l);
        let file = catalogue_file(&dir);
        match read.entry(dir.clone()).or_insert_with(|| family_settings(&dir)) {
            Err(e) => out.push(Finding::error(&at, format!("settings: the settings catalogue of family {} does not read — {e}", l.family))),
            Ok(None) => out.push(Finding::error(
                &at,
                format!("settings: family {} has no settings catalogue ({}) — a part's tunables are settings of the family that holds it", l.family, file.display()),
            )),
            Ok(Some(known)) => {
                for k in l.part.settings.iter().filter(|k| is_setting_key(k) && !known.contains_key(*k)) {
                    out.push(Finding::error(&at, format!("settings: `{k}` is not a key of family {}'s settings catalogue ({})", l.family, file.display())));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(p: &Path, text: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    const POINTS: &str = "family: snap\npoints:\n  - {id: snap.snapshot, contract: 1, what: snapshots a volume, external: false}\n";
    const SETTINGS: &str = "family: snap\nsettings:\n  - {key: snap.acme.timeout-secs, group: acme, scope: estate, store: ao-env, label: Acme timeout, type: int, default: 30, help: h}\n  - {key: snap.acme.vserver, group: acme, scope: estate, store: cfgs, label: Acme vserver, type: string, default: '', help: h}\n";

    fn part(settings: &str) -> String {
        format!("provider: acme\ntitle: Acme\nvendor: V\nwhat: W\nclass: storage\nsubclass: nas\nversion: 0.1.0\nstate: partial\nlicence: Proprietary\nsettings: {settings}\ncontributes:\n  - {{point: snap.snapshot, name: acme, load: builtin, crate: snap-lib-acme}}\n")
    }

    // tests: check, show
    #[test]
    fn a_parts_tunables_are_keys_of_its_familys_settings_catalogue() {
        let d = tempfile::tempdir().unwrap();
        let home = d.path();
        write(&home.join("snap/specs/extension-points.yaml"), POINTS);
        write(&home.join("snap/specs/configs/settings.yaml"), SETTINGS);
        write(&home.join("snap/specs/providers/acme.yaml"), &part("[snap.acme.timeout-secs, snap.acme.vserver]"));
        let cat = crate::installed(home);
        assert!(cat.findings.is_empty(), "{:?}", cat.findings);
        assert!(check(&cat).is_empty(), "{:?}", check(&cat));
        let t = of(&cat.parts[0]);
        assert_eq!(t.len(), 2);
        assert_eq!((t[0].key.as_str(), t[0].declared, t[0].label.as_deref(), t[0].default.as_deref(), t[0].env.as_deref()), ("snap.acme.timeout-secs", true, Some("Acme timeout"), Some("30"), Some("AO_SNAP_ACME_TIMEOUT_SECS")));
        assert_eq!((t[1].store.as_deref(), t[1].env.as_deref()), (Some("cfgs"), None), "a cfgs setting has no variable");
    }

    // tests: check
    #[test]
    fn a_key_the_catalogue_does_not_declare_is_an_error_and_so_is_no_catalogue() {
        let d = tempfile::tempdir().unwrap();
        let home = d.path();
        write(&home.join("snap/specs/extension-points.yaml"), POINTS);
        write(&home.join("snap/specs/configs/settings.yaml"), SETTINGS);
        write(&home.join("snap/specs/providers/acme.yaml"), &part("[snap.acme.timeout-secs, snap.acme.no-such]"));
        let cat = crate::installed(home);
        let f = check(&cat);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(f[0].message.contains("`snap.acme.no-such` is not a key of family snap's settings catalogue"), "{}", f[0].message);
        assert!(!of(&cat.parts[0])[1].declared);
        std::fs::remove_file(home.join("snap/specs/configs/settings.yaml")).unwrap();
        let f = check(&crate::installed(home));
        assert!(f.len() == 1 && f[0].message.contains("has no settings catalogue"), "{f:?}");
    }

    // tests: check
    #[test]
    fn a_word_that_is_no_settings_key_and_a_key_named_twice_are_refused_by_the_part() {
        let d = tempfile::tempdir().unwrap();
        let home = d.path();
        write(&home.join("snap/specs/extension-points.yaml"), POINTS);
        write(&home.join("snap/specs/configs/settings.yaml"), SETTINGS);
        write(&home.join("snap/specs/providers/acme.yaml"), &part("[Timeout, snap.acme.vserver, snap.acme.vserver]"));
        let cat = crate::installed(home);
        let m: Vec<&str> = cat.findings.iter().map(|f| f.message.as_str()).collect();
        assert!(m.iter().any(|m| m.contains("`Timeout` is not a settings key")), "{m:?}");
        assert!(m.iter().any(|m| m.contains("`snap.acme.vserver` is named twice")), "{m:?}");
        assert!(is_setting_key("prvd.external.cancel-grace-secs") && !is_setting_key("prvd.x") && !is_setting_key("a..b.c"));
        assert_eq!(env_of("prvd.external.cancel-grace-secs"), "AO_PRVD_EXTERNAL_CANCEL_GRACE_SECS");
        assert_eq!(env_of("ao.ceph.fs.name"), "AO_CEPH_FS_NAME");
    }

    // tests: check
    #[test]
    fn a_drop_ins_tunables_are_its_holding_familys() {
        let d = tempfile::tempdir().unwrap();
        let home = d.path();
        write(&home.join("snap/specs/extension-points.yaml"), POINTS);
        write(&home.join("snap/specs/configs/settings.yaml"), SETTINGS);
        write(&home.join("snap/providers/acme/provider.yaml"), &part("[snap.acme.vserver]"));
        let cat = crate::installed(home);
        assert_eq!(family_dir(&cat.parts[0]), home.join("snap"));
        assert!(check(&cat).is_empty(), "{:?}", check(&cat));
    }
}
