//! One manifest part: `specs/providers/<provider>.yaml` in the family that
//! holds the code (provider-concept §2.3).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{is_kebab, is_semver, Finding, PointRef};

/// A manifest part — one family's contributions for one provider.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Part {
    /// the provider id: lowercase kebab, the PRODUCT (`netapp-ontap`, `sap`)
    pub provider: String,
    /// display — required of the joined provider (one part carries them)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vendor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub what: Option<String>,
    /// THE CLASS — what kind of outside system it is (a key of
    /// specs/catalogs/provider-classes.yaml: workflow, workload, database …);
    /// required of every part, the parts of one provider agree on it
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// THE SUBCLASS within the class (class › subclass › product, user
    /// 2026-11-18: storage › object): one of the class's `subclasses` —
    /// required when the class has subclasses, refused when it has none;
    /// the parts of one provider agree on it
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subclass: Option<String>,
    /// further classes a provider also belongs to (Kubernetes: workload,
    /// also container) — never the primary one, each once
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<String>,
    /// the provider's own semver for this part — never a crate version,
    /// and never the outside product's version (that is `supports`)
    pub version: String,
    /// THE PRODUCT VERSIONS the part is written and tested for — what a
    /// reader takes `version` for by mistake (user 2026-11-10: "the
    /// versions seem to be wrong"): one entry per product line or range,
    /// as the vendor names it (`PostgreSQL 16`, `vSphere 7.0–8.0`,
    /// `Kubernetes 1.28–1.34`). An entry ending in [`TESTED_MARK`]
    /// (` (tested)`) was proven by a real run of the part's test (its
    /// certification scenario or the note names it); every other entry is
    /// what the code is WRITTEN FOR — from the vendor's documentation of
    /// the CLI or API it drives, not run here. A `live` part that names
    /// `supports` names at least one tested entry; a `planned` or `stub`
    /// part names none (nothing of it ran).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub supports: Vec<String>,
    pub state: State,
    /// the licence of the PART'S CODE — never of the product it drives
    /// (that is `product_licence`)
    pub licence: Licence,
    /// THE LICENCE THE VENDOR'S PRODUCT NEEDS — what whoever runs the
    /// product must hold, never the licence of this part's code. Not set =
    /// not recorded: nobody may read it as "none needed".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub product_licence: Option<ProductLicence>,
    /// ao-onto ids this provider covers
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub systems: Vec<String>,
    /// the spelling map: the id this provider has in each family's key
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub aliases: BTreeMap<String, String>,
    /// connection type ids it uses (defined in ao-prvd/specs/connections)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub connections: Vec<String>,
    #[serde(skip_serializing_if = "Requires::is_empty")]
    pub requires: Requires,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub certification: Vec<Certification>,
    pub contributes: Vec<Contribution>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub docs: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gui: Option<serde_yaml::Value>,
    /// D16: where it installs by default and whether a family may share it
    #[serde(skip_serializing_if = "Install::is_default")]
    pub install: Install,
    /// THE DELIVERY FORMS (user 2026-11-26: "the providers can be provided
    /// as containers, VMs or as an API to an external system"): the forms
    /// the provider can be provided in — `container` (AO runs it through
    /// vcft from the family's recipe), `vm` (AO runs it through vvft from
    /// the family's recipe), `external` (it runs outside AO and is reached
    /// through its API — its connection types). Not set = external only.
    #[serde(skip_serializing_if = "Delivery::is_empty")]
    pub delivery: Delivery,
    /// THE FAMILY A PROVIDER ADDED BY HAND WAS ADDED IN (`aoex prvd add
    /// provider --family <family>`, a family's providers table): that
    /// family's table lists the provider too, besides family prvd's. A
    /// drop-in's key only; not set = it is listed where its part is and
    /// where it fills points.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub added_in: Option<String>,
    /// THE PROVIDER'S TUNABLES IN ITS FAMILY (provider-concept §2.1a): keys
    /// of the settings catalogue of the family that holds the part
    /// (`<family>/specs/configs/settings.yaml`: timeouts, defaults, the
    /// engine `auto` picks) — `aoex prvd show` lists them, `aoex prvd check`
    /// wants each one in that catalogue ([`crate::tunables`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<String>,
}

/// A delivery form: how a provider is provided to an estate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Form {
    /// an OCI image AO runs through vcft
    Container,
    /// an OS image and its first boot AO runs through vvft
    Vm,
    /// it runs outside AO; only its API is reached (a connection)
    External,
}

impl Form {
    /// The forms in their display order.
    pub const ALL: [Form; 3] = [Form::Container, Form::Vm, Form::External];

    pub fn as_str(self) -> &'static str {
        match self {
            Form::Container => "container",
            Form::Vm => "vm",
            Form::External => "external",
        }
    }
    pub fn parse(s: &str) -> Option<Form> {
        Form::ALL.into_iter().find(|f| f.as_str() == s)
    }
    /// AO runs it (container, vm) — the form needs a recipe and a platform.
    pub fn provisioned(self) -> bool {
        self != Form::External
    }
    /// The family whose platform runs the form: vcft (containers), vvft (VMs).
    pub fn runs_on(self) -> Option<&'static str> {
        match self {
            Form::Container => Some("vcft"),
            Form::Vm => Some("vvft"),
            Form::External => None,
        }
    }
}

/// One form of a part's `delivery:`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeliveryForm {
    /// container · vm: the recipe AO runs, a file of the part's family
    /// (`specs/provision/<provider>.<form>.yaml`, relative to the family's
    /// root) — the recipes stay with the family that needs the provider
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recipe: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// A part's `delivery:` — the forms it declares (none = external only).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Delivery {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container: Option<DeliveryForm>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vm: Option<DeliveryForm>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub external: Option<DeliveryForm>,
}

impl Delivery {
    fn is_empty(&self) -> bool {
        *self == Delivery::default()
    }
    pub fn get(&self, form: Form) -> Option<&DeliveryForm> {
        match form {
            Form::Container => self.container.as_ref(),
            Form::Vm => self.vm.as_ref(),
            Form::External => self.external.as_ref(),
        }
    }
    /// The forms declared, in display order.
    pub fn declared(&self) -> Vec<Form> {
        Form::ALL.into_iter().filter(|f| self.get(*f).is_some()).collect()
    }
    /// The forms offered: the declared ones, or external when none is (a
    /// part without `delivery:` is an external system's).
    pub fn forms(&self) -> Vec<Form> {
        let d = self.declared();
        if d.is_empty() { vec![Form::External] } else { d }
    }
    pub fn offers(&self, form: Form) -> bool {
        self.forms().contains(&form)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Live,
    Partial,
    #[default]
    Planned,
    Stub,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::Live => "live",
            State::Partial => "partial",
            State::Planned => "planned",
            State::Stub => "stub",
        }
    }
}

/// The licence the part's code is under — the family's own licence, as an
/// SPDX identifier (`MIT`, `MPL-2.0`, `Apache-2.0`, `AGPL-3.0-only`), or
/// `Proprietary` for closed code (not an SPDX id; SPDX has none for it).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Licence {
    #[serde(rename = "MIT")]
    Mit,
    #[serde(rename = "MPL-2.0")]
    Mpl20,
    #[serde(rename = "Apache-2.0")]
    Apache20,
    #[serde(rename = "AGPL-3.0-only")]
    Agpl30Only,
    #[default]
    Proprietary,
}

impl Licence {
    /// Every licence a part may state, as written in the part.
    pub const ALL: &'static [Licence] = &[Licence::Mit, Licence::Mpl20, Licence::Apache20, Licence::Agpl30Only, Licence::Proprietary];

    pub fn as_str(self) -> &'static str {
        match self {
            Licence::Mit => "MIT",
            Licence::Mpl20 => "MPL-2.0",
            Licence::Apache20 => "Apache-2.0",
            Licence::Agpl30Only => "AGPL-3.0-only",
            Licence::Proprietary => "Proprietary",
        }
    }

    /// Open source (an SPDX-identified licence) or closed.
    pub fn is_open(self) -> bool {
        !matches!(self, Licence::Proprietary)
    }
}

/// How a vendor licenses its product; the words of the licence register
/// (family lics).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LicenceKind {
    Perpetual,
    Subscription,
    Evaluation,
    OpenSource,
    Free,
}

impl LicenceKind {
    pub fn as_str(self) -> &'static str {
        match self {
            LicenceKind::Perpetual => "perpetual",
            LicenceKind::Subscription => "subscription",
            LicenceKind::Evaluation => "evaluation",
            LicenceKind::OpenSource => "open-source",
            LicenceKind::Free => "free",
        }
    }
    /// Does somebody have to hold a licence of it (and the register name it)?
    pub fn to_be_held(self) -> bool {
        !matches!(self, LicenceKind::OpenSource | LicenceKind::Free)
    }
}

/// THE LICENCE OF THE VENDOR'S PRODUCT (`product_licence:` of a part).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProductLicence {
    /// the product's key, a lowercase kebab word the register's product is
    /// matched with (`dell-networker`) — an identifier, never a licence key
    pub product: String,
    /// how the vendor licenses it: the ways the source names
    pub kinds: Vec<LicenceKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evaluation: Option<EvaluationTerms>,
    /// where the vendor says so: an https address
    pub source: String,
}

impl ProductLicence {
    /// Whoever runs the product holds a licence (none of its kinds is open
    /// source or free).
    pub fn to_be_held(&self) -> bool {
        self.kinds.iter().all(|k| k.to_be_held())
    }
}

/// The vendor's terms of an evaluation. A value the source does not say
/// stays away: not recorded is never a guess.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EvaluationTerms {
    /// may the product be evaluated at all
    pub possible: bool,
    /// how long, in days
    #[serde(skip_serializing_if = "Option::is_none")]
    pub days: Option<u32>,
    /// how often it can be extended
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extensions: Option<u32>,
    /// by how many days each time
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extension_days: Option<u32>,
}

/// D16: `local` = the family's subtree, that family only; `shared` = the
/// prvd subtree, every family with a point the provider fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    Local,
    Shared,
}

impl Scope {
    pub fn as_str(self) -> &'static str {
        match self {
            Scope::Local => "local",
            Scope::Shared => "shared",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Install {
    /// not set = derived: shared when the provider has parts in several
    /// families, local when in one
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<Scope>,
    /// `false` forbids `aoex prvd share` (a provider certified for one
    /// family only); not set = true
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shareable: Option<bool>,
}

impl Install {
    fn is_default(&self) -> bool {
        *self == Install::default()
    }
    pub fn shareable(&self) -> bool {
        self.shareable.unwrap_or(true)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Requires {
    /// provider protocol versions the part speaks (external contributions)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub protocol: Vec<u32>,
    /// per extension point, the contract version it needs (`wfen.runner: 1`)
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub points: BTreeMap<String, u32>,
    /// optionally a family's cohort (`wfen: ">=1.0.71"`)
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub families: BTreeMap<String, String>,
    /// THE EXTERNAL COMPONENTS it calls (provider-concept §2.1a): the vendor
    /// programs that must be on the host's PATH (`govc`, `clamscan`) — the
    /// probe checks them; AO never ships them
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<String>,
}

impl Requires {
    fn is_empty(&self) -> bool {
        *self == Requires::default()
    }
}

/// The suffix of a `supports` entry a real run proved (` (tested)`).
pub const TESTED_MARK: &str = " (tested)";

/// One `supports` entry read: the product version and whether a real run
/// proved it.
pub fn supports_entry(entry: &str) -> (&str, bool) {
    match entry.strip_suffix(TESTED_MARK) {
        Some(v) => (v.trim_end(), true),
        None => (entry, false),
    }
}

// the certification record: its model, its rules and its views
pub use crate::certification::{Certification, CERT_STATUSES};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Load {
    /// linked into the family's binary
    #[default]
    Builtin,
    /// a program speaking the provider protocol
    External,
}

impl Load {
    pub fn as_str(self) -> &'static str {
        match self {
            Load::Builtin => "builtin",
            Load::External => "external",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edition {
    Tiny,
    Enterprise,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Exec {
    pub program: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
}

/// One implementation of one extension point for the provider.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Contribution {
    /// `<family>.<point>`, optionally `@<contract>`
    pub point: String,
    /// the selection key value in the host family (`runner: sap` → `sap`)
    pub name: String,
    pub load: Load,
    /// builtin: the crate that implements it
    #[serde(rename = "crate", skip_serializing_if = "Option::is_none")]
    pub krate: Option<String>,
    /// external: the program and its leading arguments
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exec: Option<Exec>,
    /// external: a protocol version, or `line` (exit code + marker lines)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub protocol: Option<serde_yaml::Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub operations: Vec<String>,
    /// names from the fleet vocabulary ao-ao/specs/params/params.yaml
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edition: Option<Edition>,
    /// not set = the part's state
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<State>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// only for `pkgm.provisioner`: {runs, provides, endpoint}
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service: Option<serde_yaml::Value>,
    /// external: what one call may take — `{cpu_percent, memory, tasks,
    /// network}` (prvd_protocol::limits); no network unless `network: true`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limits: Option<prvd_protocol::Limits>,
}

impl Contribution {
    pub fn point_ref(&self) -> Result<PointRef, String> {
        PointRef::parse(&self.point)
    }
}

const PART_KEYS: &[&str] = &[
    "provider", "title", "vendor", "what", "class", "subclass", "also", "version", "supports", "state", "licence", "product_licence", "systems", "aliases", "connections",
    "requires", "certification", "contributes", "docs", "gui", "install", "delivery", "added_in", "settings",
];
const DELIVERY_FORM_KEYS: &[&str] = &["recipe", "note"];
const CONTRIBUTION_KEYS: &[&str] = &[
    "point", "name", "load", "crate", "exec", "protocol", "operations", "params", "edition", "state", "note", "limits",
    "service",
];
const REQUIRED_PART_KEYS: &[&str] = &["provider", "version", "state", "licence", "contributes"];

impl Part {
    /// Parse a part. `at` names it in the messages (its file).
    pub fn parse(text: &str, at: &str) -> Result<Part, Finding> {
        serde_yaml::from_str(text).map_err(|e| Finding::error(at, format!("not a provider part: {e}")))
    }

    /// Parse and validate a part; `stem` is the file's stem (the provider
    /// id it must carry). Returns the part (when it parses) and every
    /// finding.
    pub fn load(text: &str, at: &str, stem: Option<&str>) -> (Option<Part>, Vec<Finding>) {
        Part::load_as(text, at, stem, false)
    }

    /// [`Part::load`] for a part of either kind. `drop_in` = it is a drop-in
    /// of an installation (`…/providers/<p>/provider.yaml`): it may be a
    /// REGISTERED provider — the system named (title, vendor, class) with
    /// no code yet, `contributes: []` — which a part shipped with a family
    /// never is.
    pub fn load_as(text: &str, at: &str, stem: Option<&str>, drop_in: bool) -> (Option<Part>, Vec<Finding>) {
        let mut out = Vec::new();
        let raw: serde_yaml::Value = match serde_yaml::from_str(text) {
            Ok(v) => v,
            Err(e) => return (None, vec![Finding::error(at, format!("not YAML: {e}"))]),
        };
        out.extend(unknown_keys(&raw, at));
        let part = match Part::parse(text, at) {
            Ok(p) => p,
            Err(f) => {
                out.push(f);
                return (None, out);
            }
        };
        out.extend(part.validate_as(at, stem, drop_in));
        (Some(part), out)
    }

    /// The rules one part must keep on its own (the joined rules are the
    /// catalogue's).
    pub fn validate(&self, at: &str, stem: Option<&str>) -> Vec<Finding> {
        self.validate_as(at, stem, false)
    }

    /// [`Part::validate`] for a part of either kind: a drop-in (`drop_in`)
    /// may contribute nothing — a registered provider (`aoex prvd add
    /// provider`); every other rule is the same.
    pub fn validate_as(&self, at: &str, stem: Option<&str>, drop_in: bool) -> Vec<Finding> {
        let mut f = Vec::new();
        let mut err = |m: String| f.push(Finding::error(at, m));
        if !is_kebab(&self.provider) {
            err(format!("provider `{}` is not a lowercase kebab id (the product slug: netapp-ontap, sap)", self.provider));
        }
        if let Some(stem) = stem {
            if stem != self.provider {
                err(format!("the file is named `{stem}.yaml` but declares provider `{}` — a part is specs/providers/<provider>.yaml", self.provider));
            }
        }
        match self.class.as_deref() {
            None => err(format!("`class` is required — what kind of outside system the provider is, one of {} (ao-prvd specs/catalogs/provider-classes.yaml)", crate::class_keys())),
            Some(c) if crate::class(c).is_none() => err(format!("class `{c}` is not a provider class (one of {})", crate::class_keys())),
            Some(_) => {}
        }
        if let Some(cls) = self.class.as_deref().and_then(crate::class) {
            match self.subclass.as_deref() {
                None if !cls.subclasses.is_empty() => err(format!(
                    "`subclass` is required — class `{}` has subclasses: {} (ao-prvd specs/catalogs/provider-classes.yaml)",
                    cls.key,
                    cls.subclass_keys()
                )),
                Some(s) if cls.subclasses.is_empty() => err(format!("subclass `{s}`: class `{}` has no subclasses", cls.key)),
                Some(s) if cls.subclass(s).is_none() => {
                    err(format!("subclass `{s}` is not a subclass of `{}` (one of {})", cls.key, cls.subclass_keys()))
                }
                _ => {}
            }
        }
        let mut also_seen = std::collections::BTreeSet::new();
        for a in &self.also {
            if crate::class(a).is_none() {
                err(format!("also: `{a}` is not a provider class (one of {})", crate::class_keys()));
            } else if Some(a.as_str()) == self.class.as_deref() {
                err(format!("also: `{a}` is the primary class — `also` lists the other classes"));
            } else if !also_seen.insert(a.as_str()) {
                err(format!("also: `{a}` is listed twice"));
            }
        }
        if !is_semver(&self.version) {
            err(format!("version `{}` is not a semantic version (MAJOR.MINOR.PATCH) — the provider's own version, never a crate's", self.version));
        }
        let mut sup_seen = std::collections::BTreeSet::new();
        let mut tested = 0;
        for s in &self.supports {
            let (v, t) = supports_entry(s);
            if v.trim().is_empty() || v.trim() != v {
                err(format!("supports: `{s}` is not a product version (`PostgreSQL 16`, `vSphere 7.0–8.0`)"));
            } else if v.contains("(tested)") || v.to_ascii_lowercase().contains("tested") && v.ends_with(')') {
                err(format!("supports: `{s}` — a tested entry ends in exactly `{}`", TESTED_MARK.trim_start()));
            }
            if !sup_seen.insert(v.to_string()) {
                err(format!("supports: `{v}` is listed twice"));
            }
            tested += usize::from(t);
        }
        if !self.supports.is_empty() {
            match self.state {
                State::Live if tested == 0 => err(format!(
                    "supports: a live part names the versions its proof ran on — mark them `{}`",
                    TESTED_MARK.trim_start()
                )),
                State::Planned | State::Stub if tested > 0 => err(format!(
                    "supports: a {} part names a tested version — nothing of it ran",
                    self.state.as_str()
                )),
                _ => {}
            }
        }
        if self.contributes.is_empty() && !drop_in {
            err("contributes is empty — a part declares at least one contribution".into());
        }
        if let Some(l) = &self.product_licence {
            if !is_kebab(&l.product) {
                err("product_licence: `product` (the product's key, lowercase kebab) is required — an identifier, never a licence key".into());
            }
            if l.kinds.is_empty() {
                err("product_licence: `kinds` is required — perpetual · subscription · evaluation · open-source · free".into());
            }
            if l.kinds.iter().collect::<std::collections::BTreeSet<_>>().len() != l.kinds.len() {
                err("product_licence: a kind is listed twice".into());
            }
            if !l.source.starts_with("https://") || l.source.contains(char::is_whitespace) {
                err("product_licence: `source` is required — the https address where the vendor says so".into());
            }
            if let Some(e) = &l.evaluation {
                if !e.possible && (e.days.is_some() || e.extensions.is_some() || e.extension_days.is_some()) {
                    err("product_licence.evaluation: terms of an evaluation that is not possible".into());
                }
                if e.days == Some(0) || e.extension_days == Some(0) {
                    err("product_licence.evaluation: a number of days starts at 1 — leave out what the source does not say".into());
                }
                if e.extensions == Some(0) && e.extension_days.is_some() {
                    err("product_licence.evaluation: extension_days without an extension".into());
                }
            }
            if l.kinds.contains(&LicenceKind::Evaluation) && l.evaluation.as_ref().is_some_and(|e| !e.possible) {
                err("product_licence: kind evaluation, but evaluation.possible is false".into());
            }
        }
        for s in &self.systems {
            if !s.starts_with("ontos-") {
                err(format!("system `{s}` is not an ao-onto id (ontos-<cat>-<vendor>)"));
            }
        }
        for c in &self.connections {
            if !is_kebab(c) {
                err(format!("connection type `{c}` is not a lowercase kebab id"));
            }
        }
        for (k, v) in &self.aliases {
            if !is_kebab(k) {
                err(format!("alias key `{k}` is not a family id (or <family>-<key>)"));
            }
            if v.trim().is_empty() {
                err(format!("alias `{k}` is empty"));
            }
        }
        for (p, n) in &self.requires.points {
            match PointRef::parse(p) {
                Ok(r) if r.contract.is_some() => err(format!("requires.points key `{p}` carries @{}: the contract is the value", r.contract.unwrap_or(0))),
                Ok(_) => {}
                Err(e) => err(format!("requires.points: {e}")),
            }
            if *n == 0 {
                err(format!("requires.points `{p}`: a contract version starts at 1"));
            }
        }
        for (fam, c) in &self.requires.families {
            if !crate::is_kebab(fam) {
                err(format!("requires.families: `{fam}` is no family id"));
            }
            if let Err(e) = crate::versions::Constraint::parse(c) {
                err(format!("requires.families.{fam}: {e} — `>=1.1.70`, `>=1.1,<2`, `^1.1`, `~1.1.70`, `=1.1.72`"));
            }
        }
        if self.requires.protocol.contains(&0) {
            err("requires.protocol: a protocol version starts at 1".into());
        }
        for (i, k) in self.settings.iter().enumerate() {
            if !crate::tunables::is_setting_key(k) {
                err(format!("settings: `{k}` is not a settings key (<family>.<group>.<name>, lowercase, digits, `-`)"));
            }
            if self.settings[..i].contains(k) {
                err(format!("settings: `{k}` is named twice"));
            }
        }
        for c in &self.certification {
            if c.by.trim().is_empty() {
                err("certification: `by` (who certifies) is required".into());
            }
            if !is_semver(&c.version) {
                err(format!("certification by {}: version `{}` is not a semantic version", c.by, c.version));
            }
            if !crate::CERT_STATUSES.contains(&c.status.as_str()) {
                err(format!("certification by {}: status `{}` is not one of {}", c.by, c.status, crate::CERT_STATUSES.join(" · ")));
            }
        }
        for m in crate::certification::malformed(&self.certification, &self.version) {
            err(m);
        }
        match self.added_in.as_deref() {
            Some(_) if !drop_in => err("added_in: only a drop-in names the family it was added in (`aoex prvd add provider --family <family>`) — a part shipped with a family is listed in that family".into()),
            Some(f) if !is_kebab(f) => err(format!("added_in: `{f}` is not a family id")),
            _ => {}
        }
        if self.install.scope == Some(Scope::Shared) && self.install.shareable == Some(false) {
            err("install: scope shared with shareable: false — a provider that may not be shared cannot install shared".into());
        }
        for form in Form::ALL {
            let Some(d) = self.delivery.get(form) else { continue };
            let at_d = format!("delivery.{}", form.as_str());
            match (&d.recipe, form.provisioned()) {
                (None, true) => err(format!(
                    "{at_d}: `recipe:` is required — the family's recipe AO runs through {} (specs/provision/{}.{}.yaml)",
                    form.runs_on().unwrap_or(""),
                    self.provider,
                    form.as_str()
                )),
                (Some(_), false) => err(format!("{at_d}: an external system has no recipe — AO does not run it")),
                (Some(r), true) => {
                    let p = std::path::Path::new(r);
                    let plain = !r.trim().is_empty()
                        && r.trim() == r
                        && p.is_relative()
                        && p.components().all(|c| matches!(c, std::path::Component::Normal(_)));
                    if !plain || !(r.ends_with(".yaml") || r.ends_with(".yml")) {
                        err(format!("{at_d}: recipe `{r}` is not a YAML file of the family (a path under its root, no `..`: specs/provision/{}.{}.yaml)", self.provider, form.as_str()));
                    }
                }
                (None, false) => {}
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut external = false;
        for (i, c) in self.contributes.iter().enumerate() {
            let at_c = format!("contributes[{i}] ({} {})", c.point, c.name);
            match c.point_ref() {
                Ok(_) => {}
                Err(e) => err(format!("{at_c}: {e}")),
            }
            if c.name.trim().is_empty() {
                err(format!("{at_c}: name (the selection key value in the host family) is required"));
            }
            if !seen.insert((c.point.split('@').next().unwrap_or("").to_string(), c.name.clone())) {
                err(format!("{at_c}: declared twice"));
            }
            match c.load {
                Load::Builtin => {
                    if c.krate.as_deref().is_none_or(|k| k.trim().is_empty()) {
                        err(format!("{at_c}: load builtin needs `crate:` (the crate that implements it)"));
                    }
                    if c.exec.is_some() {
                        err(format!("{at_c}: load builtin carries `exec:` — only an external contribution is a program"));
                    }
                }
                Load::External => {
                    external = true;
                    if c.exec.as_ref().is_none_or(|e| e.program.trim().is_empty()) {
                        err(format!("{at_c}: load external needs `exec: {{program, args}}`"));
                    }
                }
            }
            if let Some(p) = &c.protocol {
                let ok = match p {
                    serde_yaml::Value::Number(n) => n.as_u64().is_some_and(|n| n >= 1),
                    serde_yaml::Value::String(s) => s == "line",
                    _ => false,
                };
                if !ok {
                    err(format!("{at_c}: protocol is a version (1, 2 …) or `line`"));
                }
                if c.load == Load::Builtin {
                    err(format!("{at_c}: protocol is for an external contribution"));
                }
            }
            for p in &c.params {
                if !is_kebab(p) {
                    err(format!("{at_c}: param `{p}` is not a fleet vocabulary name (lowercase kebab)"));
                }
            }
            for o in &c.operations {
                if o.trim().is_empty() || o.contains(char::is_whitespace) {
                    err(format!("{at_c}: operation `{o}` is not one word"));
                }
            }
            if let Some(l) = &c.limits {
                if c.load == Load::Builtin {
                    err(format!("{at_c}: limits are for an external contribution — a builtin one runs in its family's process"));
                }
                if let Err(e) = l.validate() {
                    err(format!("{at_c}: {e}"));
                }
            }
            if c.service.is_some() && !c.point.starts_with("pkgm.provisioner") {
                err(format!("{at_c}: `service:` is only for pkgm.provisioner"));
            }
        }
        if external && self.requires.protocol.is_empty() {
            err("an external contribution needs `requires.protocol` (the protocol versions it speaks)".into());
        }
        f
    }

    /// A REGISTERED PROVIDER's part (`aoex prvd add provider`): an outside
    /// system an operator names — what it is and its class — before any
    /// family holds code for it. It contributes nothing, is `planned`
    /// (nothing of it ran) and is offered as an external system only.
    pub fn registered(provider: &str, title: &str, vendor: &str, what: &str, class: &str, subclass: Option<&str>) -> Part {
        Part {
            provider: provider.to_string(),
            title: Some(title.to_string()),
            vendor: Some(vendor.to_string()),
            what: Some(what.to_string()),
            class: Some(class.to_string()),
            subclass: subclass.map(str::to_string),
            version: "0.1.0".to_string(),
            state: State::Planned,
            licence: Licence::Proprietary,
            delivery: Delivery { external: Some(DeliveryForm::default()), ..Delivery::default() },
            ..Part::default()
        }
    }

    /// The text of a drop-in's `provider.yaml` for this part.
    pub fn drop_in_text(&self) -> Result<String, String> {
        let body = serde_yaml::to_string(self).map_err(|e| e.to_string())?;
        Ok(format!(
            "# The provider {} — a drop-in of this installation, written by `aoex prvd add provider`.\n# How it is reached (endpoint, credentials by reference) is its instance: config/providers/{}/instance.yaml.\n{body}",
            self.provider, self.provider
        ))
    }

    /// The `supports` entries a real run proved (the marker removed).
    pub fn tested(&self) -> Vec<&str> {
        self.supports.iter().map(|s| supports_entry(s)).filter(|(_, t)| *t).map(|(v, _)| v).collect()
    }

    /// The state of one contribution: its own, else the part's.
    pub fn state_of(&self, c: &Contribution) -> State {
        c.state.unwrap_or(self.state)
    }
}

fn unknown_keys(raw: &serde_yaml::Value, at: &str) -> Vec<Finding> {
    let mut f = Vec::new();
    let Some(m) = raw.as_mapping() else {
        return vec![Finding::error(at, "a provider part is a mapping")];
    };
    for k in m.keys().filter_map(|k| k.as_str()) {
        if !PART_KEYS.contains(&k) {
            f.push(Finding::error(at, format!("unknown key `{k}` (known: {})", PART_KEYS.join(", "))));
        }
    }
    for k in REQUIRED_PART_KEYS {
        if !m.contains_key(*k) {
            f.push(Finding::error(at, format!("`{k}` is required")));
        }
    }
    f.extend(crate::certification::unknown_keys(m.get("certification"), at));
    match m.get("delivery") {
        None => {}
        Some(serde_yaml::Value::Mapping(dm)) => {
            for (k, v) in dm {
                let Some(k) = k.as_str() else { continue };
                if Form::parse(k).is_none() {
                    f.push(Finding::error(at, format!("delivery: unknown form `{k}` (the forms: container, vm, external)")));
                    continue;
                }
                match v {
                    serde_yaml::Value::Mapping(fm) => {
                        for fk in fm.keys().filter_map(|k| k.as_str()) {
                            if !DELIVERY_FORM_KEYS.contains(&fk) {
                                f.push(Finding::error(at, format!("delivery.{k}: unknown key `{fk}` (known: {})", DELIVERY_FORM_KEYS.join(", "))));
                            }
                        }
                    }
                    _ => f.push(Finding::error(at, format!("delivery.{k}: a mapping (`{{}}`, or `{{recipe: specs/provision/<provider>.{k}.yaml}}`)"))),
                }
            }
            if dm.is_empty() {
                f.push(Finding::error(at, "delivery: names no form — leave it out for an external system, or name container, vm, external"));
            }
        }
        Some(_) => f.push(Finding::error(at, "delivery: a mapping of forms (container, vm, external)")),
    }
    if let Some(cs) = m.get("contributes").and_then(|c| c.as_sequence()) {
        for (i, c) in cs.iter().enumerate() {
            let Some(cm) = c.as_mapping() else { continue };
            for k in cm.keys().filter_map(|k| k.as_str()) {
                if !CONTRIBUTION_KEYS.contains(&k) {
                    f.push(Finding::error(at, format!("contributes[{i}]: unknown key `{k}` (known: {})", CONTRIBUTION_KEYS.join(", "))));
                }
            }
            for k in ["point", "name", "load"] {
                if !cm.contains_key(k) {
                    f.push(Finding::error(at, format!("contributes[{i}]: `{k}` is required")));
                }
            }
        }
    }
    f
}
