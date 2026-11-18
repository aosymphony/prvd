//! THE PROVIDER CLASSES (user 2026-10-31: "the providers in the providers
//! table window have to be grouped in reasonable classes like db provider,
//! wl provider, …"): what kind of outside system a provider is. The list is
//! ao-prvd's `specs/catalogs/provider-classes.yaml`, embedded here so every
//! reader — a family's test, `aoex prvd`, a drop-in check on a host — knows
//! the same set; a part's `class:` and `also:` are validated against it.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

/// The class list as shipped (the embedded file).
pub const CLASSES_YAML: &str = include_str!("../../../specs/catalogs/provider-classes.yaml");

/// One class: its key (what a part writes), its title, its icon (one glyph,
/// a group header's), its fabrics and what it is (one line).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderClass {
    pub key: String,
    pub title: String,
    pub icon: String,
    /// THE MAPPING FROM DISCOVERED ASSETS: the disc fabric families whose
    /// assets are of this class — the part of a fabric id before the first
    /// `-` (`db-pg` → `db`), the word before `#` in a moni watch identity
    /// (`stor#fas1` → `stor`). A family is in one class at most.
    #[serde(default)]
    pub fabrics: Vec<String>,
    pub what: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClassFile {
    classes: Vec<ProviderClass>,
}

/// Parse a class list (the file's shape): every key a lowercase kebab id,
/// once; a title, an icon and a what each; every fabric family a lowercase
/// word (no `-`: it is what precedes the first one), in one class only.
pub fn parse_classes(text: &str) -> Result<Vec<ProviderClass>, String> {
    let f: ClassFile = serde_yaml::from_str(text).map_err(|e| format!("not a provider class list: {e}"))?;
    let mut seen = std::collections::BTreeSet::new();
    let mut fabric_of: std::collections::BTreeMap<&str, &str> = std::collections::BTreeMap::new();
    for c in &f.classes {
        if !crate::is_kebab(&c.key) {
            return Err(format!("class `{}` is not a lowercase kebab id", c.key));
        }
        if !seen.insert(c.key.as_str()) {
            return Err(format!("class `{}` is listed twice", c.key));
        }
        if c.title.trim().is_empty() || c.icon.trim().is_empty() || c.what.trim().is_empty() {
            return Err(format!("class `{}` needs a title, an icon and a what", c.key));
        }
        for fam in &c.fabrics {
            if !crate::is_kebab(fam) || fam.contains('-') {
                return Err(format!("class `{}`: fabric `{fam}` is not a fabric family (a lowercase word, the part of a fabric id before its first `-`)", c.key));
            }
            if let Some(other) = fabric_of.insert(fam.as_str(), c.key.as_str()) {
                return Err(if other == c.key {
                    format!("class `{}`: fabric `{fam}` is listed twice", c.key)
                } else {
                    format!("fabric `{fam}` is in two classes, `{other}` and `{}` — an asset is of one class", c.key)
                });
            }
        }
    }
    if f.classes.is_empty() {
        return Err("the class list is empty".into());
    }
    Ok(f.classes)
}

/// The provider classes, in their display order.
pub fn classes() -> &'static [ProviderClass] {
    static C: OnceLock<Vec<ProviderClass>> = OnceLock::new();
    C.get_or_init(|| parse_classes(CLASSES_YAML).expect("specs/catalogs/provider-classes.yaml parses (a unit test keeps it so)"))
}

/// One class by key.
pub fn class(key: &str) -> Option<&'static ProviderClass> {
    classes().iter().find(|c| c.key == key)
}

/// The class a discovered asset is of, by its fabric: a disc fabric id
/// (`db-pg`), a fabric family (`db`) or a moni watch identity (`stor#fas1`)
/// — the family is what precedes the first `-` or `#`. `None` = no class
/// lists that family.
pub fn class_of_fabric(fabric: &str) -> Option<&'static ProviderClass> {
    let fam = fabric.split(['-', '#']).next().unwrap_or(fabric);
    classes().iter().find(|c| c.fabrics.iter().any(|f| f == fam))
}

/// The keys, joined for a message: `workflow · workload · …`.
pub fn class_keys() -> String {
    classes().iter().map(|c| c.key.as_str()).collect::<Vec<_>>().join(" · ")
}
