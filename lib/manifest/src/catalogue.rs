//! Finding the parts and joining them (provider-concept §2.5, §2.8).
//!
//! `fleet(root)` reads a checkout: `<family>/specs/providers/*.yaml` and
//! `ao-*/specs/extension-points.yaml`. `installed(home)` reads an
//! installation: `$AO_HOME/<family>/specs/providers/*.yaml` (shipped with
//! the family), `$AO_HOME/<family>/providers/<p>/provider.yaml` (a local
//! drop-in, D16) and `$AO_HOME/prvd/providers/<p>/provider.yaml` (shared).
//! The [`Catalogue`] joins the parts by provider id.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::{is_kebab, Finding, Form, HostFile, Load, Part, Recipe, Scope, PRVD_VERBS};

/// Where a part was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// shipped with its family's specs (`<family>/specs/providers/`)
    Family,
    /// a family-local drop-in (`$AO_HOME/<family>/providers/<p>/`)
    Local,
    /// a shared drop-in (`$AO_HOME/prvd/providers/<p>/`)
    Shared,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Source::Family => "family",
            Source::Local => "local",
            Source::Shared => "shared",
        }
    }
}

/// One part and where it was found.
#[derive(Debug, Clone)]
pub struct Located {
    /// the family whose tree holds the part (`prvd` for a shared drop-in)
    pub family: String,
    pub path: PathBuf,
    pub source: Source,
    pub part: Part,
}

impl Located {
    /// The root the part's paths are relative to: its family's tree
    /// (`<family>/specs/providers/<p>.yaml` → `<family>/`), a drop-in's own
    /// directory (`…/providers/<p>/provider.yaml` → `…/providers/<p>/`).
    pub fn root(&self) -> PathBuf {
        let up = match self.source {
            Source::Family => 3,
            Source::Local | Source::Shared => 1,
        };
        let mut p = self.path.as_path();
        for _ in 0..up {
            p = p.parent().unwrap_or(p);
        }
        p.to_path_buf()
    }

    /// The recipe file of a delivery form this part declares.
    pub fn recipe_file(&self, form: Form) -> Option<PathBuf> {
        self.part.delivery.get(form).and_then(|d| d.recipe.as_ref()).map(|r| self.root().join(r))
    }

    /// The recipe of a form, read and checked: the recipe (when it parses)
    /// and every finding.
    pub fn recipe(&self, form: Form) -> Option<(Option<Recipe>, Vec<Finding>)> {
        let file = self.recipe_file(form)?;
        let at = file.display().to_string();
        Some(match std::fs::read_to_string(&file) {
            Ok(text) => {
                let (r, mut f) = Recipe::load(&text, &at, Some(&self.part.provider), Some(form));
                if let Some(ci) = r.as_ref().and_then(|r| r.cloud_init.as_ref()) {
                    if crate::recipe::placeholders(ci).is_empty() && !self.root().join(ci).is_file() {
                        f.push(Finding::error(&at, format!("cloud_init `{ci}` is not a file of family {}", self.family)));
                    }
                }
                (r, f)
            }
            Err(_) => (
                None,
                vec![Finding::error(
                    self.path.display().to_string(),
                    format!(
                        "delivery.{}: the recipe `{}` is not a file of family {} — a container or VM form needs its recipe in the family that holds the part",
                        form.as_str(),
                        self.part.delivery.get(form).and_then(|d| d.recipe.as_deref()).unwrap_or(""),
                        self.family
                    ),
                )],
            ),
        })
    }
}

/// One family's extension-points file and where it was found.
#[derive(Debug, Clone)]
pub struct LocatedPoints {
    pub family: String,
    pub path: PathBuf,
    pub host: HostFile,
}

/// The joined view: every part found, every host file, and the findings
/// of reading them.
#[derive(Debug, Clone, Default)]
pub struct Catalogue {
    pub parts: Vec<Located>,
    pub hosts: Vec<LocatedPoints>,
    /// the families seen (whether or not they hold providers)
    pub families: BTreeSet<String>,
    /// findings of reading and validating each file on its own
    pub findings: Vec<Finding>,
    /// each family's directory (its checkout, or its tree in the installation)
    pub family_dirs: BTreeMap<String, PathBuf>,
    /// true: read from an installation (one estate runs one release)
    pub installation: bool,
}

/// One provider: the parts with its id.
#[derive(Debug, Clone)]
pub struct Provider<'a> {
    pub id: String,
    pub parts: Vec<&'a Located>,
}

impl Provider<'_> {
    fn first(&self, f: impl Fn(&Part) -> Option<&String>) -> Option<String> {
        self.parts.iter().find_map(|l| f(&l.part).cloned())
    }
    pub fn title(&self) -> Option<String> {
        self.first(|p| p.title.as_ref())
    }
    pub fn vendor(&self) -> Option<String> {
        self.first(|p| p.vendor.as_ref())
    }
    pub fn what(&self) -> Option<String> {
        self.first(|p| p.what.as_ref())
    }
    /// THE CLASS: the first part's that names one (the parts agree —
    /// `Catalogue::check` refuses them when not).
    pub fn class(&self) -> Option<String> {
        self.first(|p| p.class.as_ref())
    }
    /// THE SUBCLASS: the first part's that names one (the parts agree —
    /// `Catalogue::check` refuses them when not).
    pub fn subclass(&self) -> Option<String> {
        self.first(|p| p.subclass.as_ref())
    }
    /// Is it of this subclass (of its primary class)?
    pub fn in_subclass(&self, key: &str) -> bool {
        self.subclass().as_deref() == Some(key)
    }
    /// The further classes any part lists (never the primary one).
    pub fn also(&self) -> BTreeSet<String> {
        let primary = self.class();
        self.parts.iter().flat_map(|l| l.part.also.iter().cloned()).filter(|a| Some(a) != primary.as_ref()).collect()
    }
    /// Is it of this class — the primary one or one of `also`?
    pub fn in_class(&self, key: &str) -> bool {
        self.class().as_deref() == Some(key) || self.also().contains(key)
    }
    /// The families that hold a part.
    pub fn families(&self) -> BTreeSet<String> {
        self.parts.iter().map(|l| l.family.clone()).collect()
    }
    /// The families whose points it fills.
    pub fn hosts(&self) -> BTreeSet<String> {
        self.parts
            .iter()
            .flat_map(|l| l.part.contributes.iter())
            .filter_map(|c| c.point_ref().ok().map(|r| r.family))
            .collect()
    }
    /// D16: the install scope — the one a part declares, else shared when
    /// the provider has parts in several families or fills points of
    /// several, else local.
    pub fn scope(&self) -> Scope {
        if let Some(s) = self.parts.iter().find_map(|l| l.part.install.scope) {
            return s;
        }
        if self.parts.iter().any(|l| l.source == Source::Shared) {
            return Scope::Shared;
        }
        let mut fams = self.families();
        fams.extend(self.hosts());
        if fams.len() > 1 {
            Scope::Shared
        } else {
            Scope::Local
        }
    }
    pub fn shareable(&self) -> bool {
        self.parts.iter().all(|l| l.part.install.shareable())
    }
    pub fn certified(&self) -> bool {
        self.parts.iter().any(|l| !l.part.certification.is_empty())
    }
    /// The product versions the parts are written and tested for (each
    /// part's `supports`, in the parts' order, each once; a version one
    /// part tested is tested).
    pub fn supports(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for l in &self.parts {
            for s in &l.part.supports {
                let (v, t) = crate::supports_entry(s);
                match out.iter().position(|o| crate::supports_entry(o).0 == v) {
                    Some(i) if t => out[i] = s.clone(),
                    Some(_) => {}
                    None => out.push(s.clone()),
                }
            }
        }
        out
    }
    /// THE LICENCE THE VENDOR'S PRODUCT NEEDS: the first part's that records
    /// it (the parts agree); `None` = not recorded, never "none needed".
    pub fn product_licence(&self) -> Option<&crate::ProductLicence> {
        self.parts.iter().find_map(|l| l.part.product_licence.as_ref())
    }
    /// THE DELIVERY FORMS the provider can be provided in: every form a
    /// part offers, in display order (a provider no part declares a
    /// delivery for is external).
    pub fn delivery(&self) -> Vec<Form> {
        Form::ALL.into_iter().filter(|f| self.parts.iter().any(|l| l.part.delivery.offers(*f))).collect()
    }
    /// The parts that declare a recipe for a form (container, vm) — the
    /// families that can provide it.
    pub fn recipes(&self, form: Form) -> Vec<&Located> {
        self.parts.iter().copied().filter(|l| l.part.delivery.get(form).is_some_and(|d| d.recipe.is_some())).collect()
    }
    /// The connection types the parts use.
    pub fn connections(&self) -> BTreeSet<String> {
        self.parts.iter().flat_map(|l| l.part.connections.iter().cloned()).collect()
    }
}

/// A fleet checkout's family: the directory's name (an older `ao-<family>`
/// spelling stripped) — a real directory only, so a compatibility symlink
/// `ao-<family> -> <family>` does not read the family twice.
pub(crate) fn checkout_family(dir: &Path) -> Option<String> {
    if !std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) {
        return None;
    }
    let name = dir.file_name()?.to_str()?;
    if name.starts_with('.') {
        return None;
    }
    Some(name.strip_prefix("ao-").unwrap_or(name).to_string())
}

/// The sides of the fleet's layout: open, closed, internal.
const SIDES: [&str; 4] = ["op", "cl", "internal", "in"];

/// The fleet root a directory stands for: a side directory of the layout
/// (op/, cl/, internal/ with an op/ beside it) or a checkout inside one stands for
/// the directory above it; any other directory (a flat fleet) is the root
/// itself, returned as given.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn fleet_root(dir: &Path) -> PathBuf {
    let real = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    let side = |d: &Path| d.file_name().and_then(|n| n.to_str()).is_some_and(|n| SIDES.contains(&n)) && d.parent().is_some_and(|r| r.join("op").is_dir());
    if side(&real) {
        return real.parent().map(Path::to_path_buf).unwrap_or(real);
    }
    match real.parent() {
        Some(p) if side(p) => p.parent().map(Path::to_path_buf).unwrap_or(real),
        _ => dir.to_path_buf(),
    }
}

/// The checkouts of a fleet root, by family: every real directory under
/// op/, cl/, internal/ and the root itself (a flat fleet), the first per family —
/// op before cl, so a split family is its open checkout, where its specs
/// are.
pub(crate) fn checkout_dirs(root: &Path) -> Vec<PathBuf> {
    let mut seen: BTreeMap<String, PathBuf> = BTreeMap::new();
    for base in SIDES.iter().map(|s| root.join(s)).chain([root.to_path_buf()]) {
        for dir in sorted_dirs(&base) {
            let side_dir = base == root && dir.file_name().and_then(|n| n.to_str()).is_some_and(|n| SIDES.contains(&n));
            if let Some(family) = checkout_family(&dir).filter(|_| !side_dir) {
                seen.entry(family).or_insert(dir);
            }
        }
    }
    seen.into_values().collect()
}

/// The ao checkout of a fleet root (the fleet vocabulary, REPOS.toml):
/// `op/ao`, else `ao` (a flat fleet).
pub(crate) fn ao_dir(root: &Path) -> PathBuf {
    let op = root.join("op").join("ao");
    if op.is_dir() { op } else { root.join("ao") }
}

/// Read a checkout of the fleet: every family checkout under `root`
/// (`checkout_dirs`).
pub fn fleet(root: &Path) -> Catalogue {
    let mut cat = Catalogue::default();
    for dir in checkout_dirs(root) {
        let Some(family) = checkout_family(&dir) else { continue };
        let family = family.as_str();
        if !is_kebab(family) || !dir.join("Cargo.toml").is_file() && !dir.join("specs").is_dir() {
            continue;
        }
        cat.families.insert(family.to_string());
        cat.family_dirs.insert(family.to_string(), dir.clone());
        cat.read_family(family, &dir);
    }
    cat
}

/// Read an installation: the family subtrees under `home` ($AO_HOME).
pub fn installed(home: &Path) -> Catalogue {
    let mut cat = Catalogue::default();
    for dir in sorted_dirs(home) {
        let Some(family) = dir.file_name().and_then(|n| n.to_str()).map(str::to_string) else { continue };
        if !is_kebab(&family) || !dir.join("specs").is_dir() && !dir.join("providers").is_dir() {
            continue;
        }
        cat.families.insert(family.clone());
        cat.family_dirs.insert(family.clone(), dir.clone());
        cat.installation = true;
        cat.read_family(&family, &dir);
        // drop-ins: the family's own (local), and prvd's (shared)
        let source = if family == "prvd" { Source::Shared } else { Source::Local };
        for p in sorted_dirs(&dir.join("providers")) {
            let file = p.join("provider.yaml");
            if file.is_file() {
                let stem = p.file_name().and_then(|n| n.to_str()).map(str::to_string);
                cat.read_part(&family, &file, stem.as_deref(), source);
            }
        }
    }
    cat
}

fn sorted_dirs(d: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(d)
        .map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect())
        .unwrap_or_default();
    v.sort();
    v
}

impl Catalogue {
    fn read_family(&mut self, family: &str, dir: &Path) {
        let ep = dir.join("specs").join("extension-points.yaml");
        if ep.is_file() {
            self.read_host(family, &ep);
        }
        let pd = dir.join("specs").join("providers");
        let mut files: Vec<PathBuf> = std::fs::read_dir(&pd)
            .map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "yaml")).collect())
            .unwrap_or_default();
        files.sort();
        for f in files {
            let stem = f.file_stem().and_then(|s| s.to_str()).map(str::to_string);
            self.read_part(family, &f, stem.as_deref(), Source::Family);
        }
    }

    /// Read one part file into the catalogue (findings recorded).
    pub fn read_part(&mut self, family: &str, file: &Path, stem: Option<&str>, source: Source) {
        let at = file.display().to_string();
        let text = match std::fs::read_to_string(file) {
            Ok(t) => t,
            Err(e) => {
                self.findings.push(Finding::error(&at, format!("unreadable: {e}")));
                return;
            }
        };
        // a drop-in may be a registered provider (no contribution yet)
        let (part, f) = Part::load_as(&text, &at, stem, source != Source::Family);
        self.findings.extend(f);
        if let Some(part) = part {
            self.parts.push(Located { family: family.to_string(), path: file.to_path_buf(), source, part });
        }
    }

    /// Read one extension-points file into the catalogue.
    pub fn read_host(&mut self, family: &str, file: &Path) {
        let at = file.display().to_string();
        match std::fs::read_to_string(file).map_err(|e| Finding::error(&at, format!("unreadable: {e}"))).and_then(|t| HostFile::parse(&t, &at)) {
            Ok(h) => {
                self.findings.extend(h.validate(&at, Some(family)));
                self.hosts.push(LocatedPoints { family: family.to_string(), path: file.to_path_buf(), host: h });
            }
            Err(f) => self.findings.push(f),
        }
    }

    /// The providers, by id.
    pub fn providers(&self) -> BTreeMap<String, Provider<'_>> {
        let mut m: BTreeMap<String, Provider<'_>> = BTreeMap::new();
        for l in &self.parts {
            m.entry(l.part.provider.clone())
                .or_insert_with(|| Provider { id: l.part.provider.clone(), parts: Vec::new() })
                .parts
                .push(l);
        }
        m
    }

    /// The hosted points, by id: (family, point).
    pub fn points(&self) -> BTreeMap<String, (&str, &crate::PointDef)> {
        let mut m = BTreeMap::new();
        for h in &self.hosts {
            for p in &h.host.points {
                m.insert(p.id.clone(), (h.family.as_str(), p));
            }
        }
        m
    }

    /// THE VERSION GATE: every part's `requires.families`, judged
    /// ([`crate::versions::judge`]) against `release_of(family)` — the
    /// family's release, None when not known.
    pub fn requirements(&self, release_of: &dyn Fn(&str) -> Option<String>) -> Vec<crate::versions::Requirement> {
        let mut out = Vec::new();
        for l in &self.parts {
            for (fam, c) in &l.part.requires.families {
                let present = self.families.contains(fam);
                let has = if present { release_of(fam) } else { None };
                let (state, message) = crate::versions::judge(fam, c, present, has.as_deref());
                out.push(crate::versions::Requirement { provider: l.part.provider.clone(), part: l.path.display().to_string(), family: fam.clone(), requires: c.clone(), has, state, message });
            }
        }
        out
    }

    /// The release of a family: in a checkout its cohort tag (`git
    /// describe --tags --match v[0-9]*`, the `v` dropped), in an installation
    /// `estate` (the release the estate runs).
    pub fn release_of(&self, family: &str, estate: &str) -> Option<String> {
        if self.installation {
            return Some(estate.to_string()).filter(|s| !s.is_empty());
        }
        let dir = self.family_dirs.get(family)?;
        let out = std::process::Command::new("git").arg("-C").arg(dir).args(["describe", "--tags", "--match", "v[0-9]*"]).stderr(std::process::Stdio::null()).output().ok()?;
        let t = String::from_utf8_lossy(&out.stdout).trim().to_string();
        (out.status.success() && !t.is_empty()).then(|| t.strip_prefix('v').unwrap_or(&t).to_string())
    }

    /// Every finding: each file's own, and the joined rules. `types` = the
    /// known connection type ids (None = not checked).
    pub fn check(&self, types: Option<&BTreeSet<String>>) -> Vec<Finding> {
        let mut f = self.findings.clone();
        // D17: a family id never equals a prvd verb
        for fam in &self.families {
            if PRVD_VERBS.contains(&fam.as_str()) {
                f.push(Finding::error(format!("family {fam}"), format!("the family id `{fam}` equals a prvd verb — `aoex prvd {fam} …` could not tell them apart")));
            }
        }
        let points = self.points();
        let hosting: BTreeSet<&str> = self.hosts.iter().map(|h| h.family.as_str()).collect();
        let mut claimed: BTreeMap<(String, String), String> = BTreeMap::new();
        for (id, p) in self.providers() {
            let at = format!("provider {id}");
            if p.title().is_none() || p.vendor().is_none() || p.what().is_none() {
                f.push(Finding::error(&at, "no part carries title, vendor and what — one part of a provider names it"));
            }
            let classes: BTreeSet<&str> = p.parts.iter().filter_map(|l| l.part.class.as_deref()).collect();
            // a part without one is refused on its own (Part::validate)
            if classes.len() > 1 {
                f.push(Finding::error(&at, format!("its parts name different classes ({}) — one provider is of one primary class; a second nature goes in `also:`", classes.into_iter().collect::<Vec<_>>().join(", "))));
            }
            let subclasses: BTreeSet<&str> = p.parts.iter().filter_map(|l| l.part.subclass.as_deref()).collect();
            if subclasses.len() > 1 {
                f.push(Finding::error(&at, format!("its parts name different subclasses ({}) — one provider is of one subclass", subclasses.into_iter().collect::<Vec<_>>().join(", "))));
            }
            let mut needs = p.parts.iter().filter_map(|l| l.part.product_licence.as_ref());
            if let Some(first) = needs.next() {
                if needs.any(|n| n != first) {
                    f.push(Finding::error(&at, "its parts record different product licences — one product is licensed one way; record it in one part"));
                }
            }
            if p.certified() {
                let versions: BTreeSet<&str> = p.parts.iter().map(|l| l.part.version.as_str()).collect();
                if versions.len() > 1 {
                    f.push(Finding::error(&at, format!("a certified provider's parts share one version; found {}", versions.into_iter().collect::<Vec<_>>().join(", "))));
                }
            }
            let scopes: BTreeSet<&str> = p.parts.iter().filter_map(|l| l.part.install.scope.map(Scope::as_str)).collect();
            if scopes.len() > 1 {
                f.push(Finding::error(&at, "its parts declare different install scopes"));
            }
            if !p.shareable() && p.scope() == Scope::Shared {
                f.push(Finding::error(&at, "shareable: false, but it has parts in several families (derived scope shared) — declare install.scope: local"));
            }
            if let Some(types) = types {
                for c in p.connections() {
                    if !types.contains(&c) {
                        f.push(Finding::error(&at, format!("connection type `{c}` is not defined (ao-prvd/specs/connections/{c}.yaml)")));
                    }
                }
            }
            for l in &p.parts {
                let at_p = l.path.display().to_string();
                // a container or VM form: its recipe is a file of the
                // part's family, and a sound one
                for form in [Form::Container, Form::Vm] {
                    if let Some((_, findings)) = l.recipe(form) {
                        f.extend(findings);
                    }
                }
                for (pt, n) in &l.part.requires.points {
                    if let Some((_, def)) = points.get(pt) {
                        if def.contract != *n {
                            f.push(Finding::error(&at_p, format!("requires {pt} contract {n}; its host has contract {}", def.contract)));
                        }
                    }
                }
                for c in &l.part.contributes {
                    let Ok(r) = c.point_ref() else { continue };
                    let pid = r.id();
                    if let Some(prev) = claimed.insert((pid.clone(), c.name.clone()), id.clone()) {
                        if prev != id {
                            f.push(Finding::error(&at_p, format!("{pid} `{}` is claimed by providers {prev} and {id}", c.name)));
                        }
                    }
                    match points.get(&pid) {
                        Some((_, def)) => {
                            if let Some(n) = r.contract {
                                if n != def.contract {
                                    f.push(Finding::error(&at_p, format!("{} needs contract {n}; {pid} has contract {}", c.name, def.contract)));
                                }
                            }
                            if c.load == Load::External && !def.external {
                                f.push(Finding::warning(&at_p, format!("{pid} `{}` is external, but the host has no external adapter yet — it cannot run until it has", c.name)));
                            }
                        }
                        None if hosting.contains(r.family.as_str()) => {
                            f.push(Finding::error(&at_p, format!("{pid} is not an extension point of {} (its specs/extension-points.yaml)", r.family)));
                        }
                        None => {
                            f.push(Finding::warning(&at_p, format!("{pid}: family {} declares no extension points here — not checked", r.family)));
                        }
                    }
                }
            }
        }
        f.sort_by(|a, b| (a.level, &a.at, &a.message).cmp(&(b.level, &b.at, &b.message)));
        f.dedup();
        f
    }

    /// The catalogue as data (the generated `specs/catalogs/providers.yaml`
    /// and `--output json`). Paths are relative to `base` when under it.
    pub fn to_value(&self, base: Option<&Path>) -> Value {
        let rel = |p: &Path| base.and_then(|b| p.strip_prefix(b).ok()).unwrap_or(p).display().to_string();
        let mut providers = serde_json::Map::new();
        for (id, p) in self.providers() {
            let parts: Vec<Value> = p
                .parts
                .iter()
                .map(|l| {
                    let mut v = serde_json::to_value(&l.part).unwrap_or(Value::Null);
                    if let Some(m) = v.as_object_mut() {
                        for k in ["provider", "title", "vendor", "what", "class", "subclass", "also"] {
                            m.remove(k);
                        }
                    }
                    json!({ "family": l.family, "file": rel(&l.path), "source": l.source.as_str(), "part": v })
                })
                .collect();
            let mut entry = json!({
                    "title": p.title(), "vendor": p.vendor(), "what": p.what(),
                    "class": p.class(), "subclass": p.subclass(), "also": p.also(), "supports": p.supports(),
                    "scope": p.scope().as_str(), "shareable": p.shareable(),
                    "families": p.families(), "hosts": p.hosts(), "connections": p.connections(),
                    "delivery": p.delivery(),
                    "parts": parts,
                });
            // said only where it is recorded: a provider without it is "not
            // recorded" to every reader
            if let Some(l) = p.product_licence() {
                entry["product_licence"] = json!(l);
            }
            providers.insert(id.clone(), entry);
        }
        let mut points = serde_json::Map::new();
        for h in &self.hosts {
            points.insert(h.family.clone(), json!({ "file": rel(&h.path), "points": h.host.points }));
        }
        // THE CLASSES, in their display order, each with its fabrics and its
        // providers (by primary class; `also` lists the others that are of
        // it too), and its subclasses with theirs (class › subclass ›
        // product)
        let provs = self.providers();
        let classes: Vec<Value> = crate::classes()
            .iter()
            .map(|c| {
                let primary: Vec<&str> = provs.values().filter(|p| p.class().as_deref() == Some(c.key.as_str())).map(|p| p.id.as_str()).collect();
                let also: Vec<&str> = provs.values().filter(|p| p.also().contains(&c.key)).map(|p| p.id.as_str()).collect();
                let subs: Vec<Value> = c
                    .subclasses
                    .iter()
                    .map(|s| {
                        let of: Vec<&str> = provs
                            .values()
                            .filter(|p| p.class().as_deref() == Some(c.key.as_str()) && p.in_subclass(&s.key))
                            .map(|p| p.id.as_str())
                            .collect();
                        json!({ "key": s.key, "title": s.title, "fabrics": s.fabrics, "what": s.what, "providers": of })
                    })
                    .collect();
                let mut v = json!({ "key": c.key, "title": c.title, "icon": c.icon, "fabrics": c.fabrics, "what": c.what, "providers": primary, "also": also });
                if !subs.is_empty() {
                    v["subclasses"] = Value::Array(subs);
                    v["default_subclass"] = json!(c.default_subclass);
                }
                v
            })
            .collect();
        json!({ "classes": classes, "providers": providers, "points": points })
    }
}
