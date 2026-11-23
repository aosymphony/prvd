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
/// a group header's), its fabrics, what it is (one line) and its
/// subclasses (class › subclass › product, user 2026-11-18).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderClass {
    pub key: String,
    pub title: String,
    pub icon: String,
    /// THE MAPPING FROM DISCOVERED ASSETS: the disc fabric families whose
    /// assets are of this class — the part of a fabric id before the first
    /// `-` (`db-pg` → `db`), the word before `#` in a moni watch identity
    /// (`stor#fas1` → `stor`). The fallback: a subclass's more specific
    /// entry wins over it (the longest match).
    #[serde(default)]
    pub fabrics: Vec<String>,
    pub what: String,
    /// the subclass of an asset whose fabric matches only the class's own
    /// fabrics; none = such an asset is unspecified
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_subclass: Option<String>,
    /// THE SUBCLASSES, in their display order — only a class with more than
    /// 4 products has them; every part of such a class names one
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subclasses: Vec<ProviderSubclass>,
    /// THE MULTIPROTOCOL SYSTEMS of the class (user 2026-11-23): an array
    /// that serves more than one of the class's subclasses — an ONTAP NAS
    /// and SAN and S3, a FlashArray volumes and file. Its fabric keeps ONE
    /// place (its entry in a subclass's `fabrics`: the default); here it
    /// names every subclass it may be found serving.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub multiprotocol: Vec<MultiProtocol>,
}

/// The fabrics of one multiprotocol system and the subclasses (protocols)
/// it may serve, its default first. A reader shows an asset of such a
/// fabric under every one of them disc discovered on it; none discovered —
/// under its default alone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MultiProtocol {
    pub fabrics: Vec<String>,
    pub protocols: Vec<String>,
}

/// One subclass of a class: its key (what a part writes as `subclass:`),
/// title, what, and its fabrics — disc fabric ids or families more
/// specific than the class's (`db-pg`, `objstor`, `net-f5`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderSubclass {
    pub key: String,
    pub title: String,
    #[serde(default)]
    pub fabrics: Vec<String>,
    pub what: String,
}

impl ProviderClass {
    /// One of its subclasses by key.
    pub fn subclass(&self, key: &str) -> Option<&ProviderSubclass> {
        self.subclasses.iter().find(|s| s.key == key)
    }
    /// Its subclass keys, joined for a message: `block · nas · …`.
    pub fn subclass_keys(&self) -> String {
        self.subclasses.iter().map(|s| s.key.as_str()).collect::<Vec<_>>().join(" · ")
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClassFile {
    classes: Vec<ProviderClass>,
}

/// Parse a class list (the file's shape): every key a lowercase kebab id,
/// once; a title, an icon and a what each; every class fabric a family (a
/// lowercase word, no `-`: it is what precedes the first one); every
/// subclass a kebab key once in its class, with a title and a what, its
/// fabrics kebab ids; a default subclass one of the class's; every fabric
/// entry (class or subclass) once in the whole list.
pub fn parse_classes(text: &str) -> Result<Vec<ProviderClass>, String> {
    let f: ClassFile = serde_yaml::from_str(text).map_err(|e| format!("not a provider class list: {e}"))?;
    let mut seen = std::collections::BTreeSet::new();
    let mut fabric_of: std::collections::BTreeMap<&str, String> = std::collections::BTreeMap::new();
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
            if let Some(other) = fabric_of.insert(fam.as_str(), c.key.clone()) {
                return Err(if other == c.key {
                    format!("class `{}`: fabric `{fam}` is listed twice", c.key)
                } else {
                    format!("fabric `{fam}` is in two places, `{other}` and `{}` — an asset is of one class", c.key)
                });
            }
        }
        let mut sub_seen = std::collections::BTreeSet::new();
        for s in &c.subclasses {
            if !crate::is_kebab(&s.key) {
                return Err(format!("class `{}`: subclass `{}` is not a lowercase kebab id", c.key, s.key));
            }
            if !sub_seen.insert(s.key.as_str()) {
                return Err(format!("class `{}`: subclass `{}` is listed twice", c.key, s.key));
            }
            if s.title.trim().is_empty() || s.what.trim().is_empty() {
                return Err(format!("class `{}`: subclass `{}` needs a title and a what", c.key, s.key));
            }
            let at = format!("{} › {}", c.key, s.key);
            for fab in &s.fabrics {
                if !crate::is_kebab(fab) {
                    return Err(format!("{at}: fabric `{fab}` is not a lowercase kebab fabric id or family"));
                }
                if let Some(other) = fabric_of.insert(fab.as_str(), at.clone()) {
                    return Err(format!("fabric `{fab}` is in two places, `{other}` and `{at}` — an asset is of one subclass"));
                }
            }
        }
        for m in &c.multiprotocol {
            if m.fabrics.is_empty() || m.protocols.len() < 2 {
                return Err(format!("class `{}`: a multiprotocol record needs its fabrics and two or more protocols", c.key));
            }
            for (i, p) in m.protocols.iter().enumerate() {
                if c.subclass(p).is_none() {
                    return Err(format!("class `{}`: multiprotocol {}: protocol `{p}` is not one of its subclasses ({})", c.key, m.fabrics.join(", "), c.subclass_keys()));
                }
                if m.protocols[..i].contains(p) {
                    return Err(format!("class `{}`: multiprotocol {}: protocol `{p}` is listed twice", c.key, m.fabrics.join(", ")));
                }
            }
            for fab in &m.fabrics {
                if !crate::is_kebab(fab) {
                    return Err(format!("class `{}`: multiprotocol fabric `{fab}` is not a lowercase kebab fabric id", c.key));
                }
                if c.multiprotocol.iter().flat_map(|x| x.fabrics.iter()).filter(|x| *x == fab).count() > 1 {
                    return Err(format!("class `{}`: multiprotocol fabric `{fab}` is listed twice", c.key));
                }
            }
        }
        match c.default_subclass.as_deref() {
            Some(d) if c.subclasses.is_empty() => {
                return Err(format!("class `{}`: default_subclass `{d}` but the class has no subclasses", c.key));
            }
            Some(d) if c.subclass(d).is_none() => {
                return Err(format!("class `{}`: default_subclass `{d}` is not one of its subclasses ({})", c.key, c.subclass_keys()));
            }
            _ => {}
        }
    }
    if f.classes.is_empty() {
        return Err("the class list is empty".into());
    }
    for c in &f.classes {
        for m in &c.multiprotocol {
            for fab in &m.fabrics {
                match place_of_fabric_in(&f.classes, fab) {
                    Some((pc, Some(ps))) if pc.key == c.key && m.protocols.contains(&ps.key) => {}
                    Some((pc, ps)) => {
                        return Err(format!(
                            "class `{}`: multiprotocol fabric `{fab}` is placed in {} › {} — its default must be one of its protocols ({})",
                            c.key,
                            pc.key,
                            ps.map(|s| s.key.as_str()).unwrap_or("unspecified"),
                            m.protocols.join(", ")
                        ));
                    }
                    None => return Err(format!("class `{}`: multiprotocol fabric `{fab}` matches no fabric entry", c.key)),
                }
            }
        }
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

/// Does fabric entry `entry` (`db`, `db-pg`, `objstor`) match the fabric
/// `fabric` — the same id, or an id that continues it after a `-`?
fn entry_matches(entry: &str, fabric: &str) -> bool {
    fabric == entry || fabric.strip_prefix(entry).is_some_and(|r| r.starts_with('-'))
}

/// THE PLACE OF A DISCOVERED ASSET, by its fabric (its discovery type: a
/// disc fabric id `db-pg`, a family `db`, a moni watch identity `stor#fas1`
/// — the part before `#`), in a given class list: the class and subclass
/// of the LONGEST matching fabric entry. A subclass's entry gives that
/// subclass; a class's gives its default subclass, else none (unspecified).
/// `None` = no entry matches.
pub fn place_of_fabric_in<'a>(list: &'a [ProviderClass], fabric: &str) -> Option<(&'a ProviderClass, Option<&'a ProviderSubclass>)> {
    let f = fabric.split('#').next().unwrap_or(fabric).trim();
    let mut best: Option<(usize, &ProviderClass, Option<&ProviderSubclass>)> = None;
    let mut consider = |len: usize, c: &'a ProviderClass, s: Option<&'a ProviderSubclass>| {
        if best.as_ref().is_none_or(|(l, _, _)| len > *l) {
            best = Some((len, c, s));
        }
    };
    for c in list {
        for e in c.fabrics.iter().filter(|e| entry_matches(e, f)) {
            consider(e.len(), c, None);
        }
        for s in &c.subclasses {
            for e in s.fabrics.iter().filter(|e| entry_matches(e, f)) {
                consider(e.len(), c, Some(s));
            }
        }
    }
    best.map(|(_, c, s)| (c, s.or_else(|| c.default_subclass.as_deref().and_then(|d| c.subclass(d)))))
}

/// THE PROTOCOLS A FABRIC MAY SERVE, in a given class list: the subclasses
/// of its class a multiprotocol record names for it (the longest matching
/// fabric of the records decides), its default first. Empty = the fabric
/// has its one place.
pub fn protocols_of_fabric_in<'a>(list: &'a [ProviderClass], fabric: &str) -> Vec<&'a ProviderSubclass> {
    let f = fabric.split('#').next().unwrap_or(fabric).trim();
    let Some((c, _)) = place_of_fabric_in(list, f) else { return Vec::new() };
    c.multiprotocol
        .iter()
        .flat_map(|m| m.fabrics.iter().filter(|e| entry_matches(e, f)).map(move |e| (e.len(), m)))
        .max_by_key(|(l, _)| *l)
        .map(|(_, m)| m.protocols.iter().filter_map(|p| c.subclass(p)).collect())
        .unwrap_or_default()
}

/// The protocols a fabric may serve (as [`protocols_of_fabric_in`], the
/// shipped list).
pub fn protocols_of_fabric(fabric: &str) -> Vec<&'static ProviderSubclass> {
    protocols_of_fabric_in(classes(), fabric)
}

/// The class a discovered asset is of, by its fabric: a disc fabric id
/// (`db-pg`), a fabric family (`db`) or a moni watch identity (`stor#fas1`)
/// — the longest matching entry of a class or one of its subclasses
/// decides. `None` = no class lists it.
pub fn class_of_fabric(fabric: &str) -> Option<&'static ProviderClass> {
    place_of_fabric_in(classes(), fabric).map(|(c, _)| c)
}

/// The subclass a discovered asset is of, by its fabric (as
/// [`class_of_fabric`]): the subclass whose entry is the longest match,
/// else its class's default subclass. `None` = unspecified (or no class).
pub fn subclass_of_fabric(fabric: &str) -> Option<&'static ProviderSubclass> {
    place_of_fabric_in(classes(), fabric).and_then(|(_, s)| s)
}

/// The keys, joined for a message: `workflow · workload · …`.
pub fn class_keys() -> String {
    classes().iter().map(|c| c.key.as_str()).collect::<Vec<_>>().join(" · ")
}
