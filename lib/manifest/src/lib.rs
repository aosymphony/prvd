//! THE PROVIDER MANIFEST (ao-ao/docs/md/provider-concept.md §2.3, ruled
//! 2026-10-19).
//!
//! A **family** hosts **extension points** (`specs/extension-points.yaml`).
//! A **provider** is everything the fleet does with one outside system; it
//! is declared in **manifest parts**, one `specs/providers/<provider>.yaml`
//! per family that holds code for it, beside that code. This crate parses
//! and validates one part ([`Part`]), one host file ([`HostFile`]), finds
//! them in a checkout ([`fleet`]) or an installation ([`installed`]), and
//! joins the parts of one provider id into the [`Catalogue`].
//!
//! Every part names its provider's CLASS ([`classes`]: workflow, workload,
//! database, identity …), the one list in specs/catalogs/provider-classes.yaml,
//! and its SUBCLASS when the class has subclasses (class › subclass ›
//! product: storage › object › netapp-storagegrid).
//!
//! A part may declare its DELIVERY ([`Delivery`]: container · vm ·
//! external); a container or VM form names a [`Recipe`] of its family, and
//! the form an estate uses per provider is its [`Instance`] file.
//!
//! The EXIT POINTS of the families' activities (user-exits.md §4.1) are
//! read and gathered by [`exits`] into the fleet's exits catalogue.
//!
//! Nothing here depends on a family: the contracts stay with their hosts
//! (`TaskRunner` in wfen, `SnapshotProvider` in fndn …); a point is data.

mod catalogue;
pub mod certification;
mod classes;
pub mod events;
pub mod exits;
pub mod instance;
mod part;
mod points;
pub mod recipe;
pub mod tunables;
pub mod versions;

pub use classes::{
    class, class_keys, class_of_fabric, classes, parse_classes, place_of_fabric_in, protocols_of_fabric, protocols_of_fabric_in,
    subclass_of_fabric, MultiProtocol, ProviderClass, ProviderSubclass, CLASSES_YAML,
};
pub use catalogue::{fleet, installed, Catalogue, Located, LocatedPoints, Provider, Source};
pub use part::{
    supports_entry, Certification, Contribution, Delivery, DeliveryForm, Edition, EvaluationTerms, Exec, Form, Install, Licence, LicenceKind, Load, Part, ProductLicence, Requires, Scope, State,
    CERT_STATUSES, TESTED_MARK,
};
pub use instance::{Instance, InstanceHealth, InstanceScope, Stamp};
pub use points::{HostFile, PointDef, PointRef};
pub use recipe::Recipe;

/// The verbs of `aoex prvd` (D17: the first word after `prvd` is a family
/// id or one of these — so no family may be named like one; the gate in
/// [`Catalogue::check`] and ao-aoex's dispatcher test refuse it).
pub const PRVD_VERBS: &[&str] = &[
    "help", "list", "show", "check", "connections", "points", "catalogue", "share", "unshare", "install",
    "uninstall", "describe", "invoke", "status", "cancel", "logs", "secret", "read",
    // the lifecycle (provider-concept §2.1c)
    "activate", "deactivate", "suspend", "resume", "probe", "admit", "audit",
    // the delivery (provider-concept §2.1f): the form an estate uses
    "provision", "deprovision", "connect", "set",
    // the conformance kit
    "test",
    // the scaffold of an external provider
    "create",
    // a provider registered at this installation (a drop-in written)
    "add",
    // what AO runs for a provider: started, stopped, its image updated
    "start", "stop", "update",
    // a provider added by hand: what it holds, or what answers at its endpoint
    "discover",
];

/// One finding of a check: an error fails it, a warning is reported.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Finding {
    pub level: Level,
    /// where: a file, or `provider <id>`
    pub at: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Error,
    Warning,
}

impl Finding {
    pub fn error(at: impl Into<String>, message: impl Into<String>) -> Self {
        Finding { level: Level::Error, at: at.into(), message: message.into() }
    }
    pub fn warning(at: impl Into<String>, message: impl Into<String>) -> Self {
        Finding { level: Level::Warning, at: at.into(), message: message.into() }
    }
}

impl std::fmt::Display for Finding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let l = match self.level {
            Level::Error => "error",
            Level::Warning => "warning",
        };
        write!(f, "{l}: {}: {}", self.at, self.message)
    }
}

/// A provider id, a connection type id, a family id: lowercase kebab
/// (`netapp-ontap`, `sap`), starting with a letter.
pub fn is_kebab(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b[0].is_ascii_lowercase()
        && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
        && !s.ends_with('-')
        && !s.contains("--")
}

/// A semantic version `MAJOR.MINOR.PATCH[-pre][+build]` (no leading `v`,
/// no leading zeros) — a provider's own version, never a crate's.
pub fn is_semver(s: &str) -> bool {
    let core = s.split(['-', '+']).next().unwrap_or("");
    let rest = &s[core.len()..];
    let nums: Vec<&str> = core.split('.').collect();
    let num_ok = |n: &&str| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()) && (n.len() == 1 || !n.starts_with('0'));
    if nums.len() != 3 || !nums.iter().all(num_ok) {
        return false;
    }
    if rest.is_empty() {
        return true;
    }
    let ident_ok = |p: &str| !p.is_empty() && p.split('.').all(|i| !i.is_empty() && i.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-'));
    let (pre, build) = match rest.strip_prefix('-') {
        Some(r) => match r.split_once('+') {
            Some((p, b)) => (Some(p), Some(b)),
            None => (Some(r), None),
        },
        None => (None, rest.strip_prefix('+')),
    };
    pre.is_none_or(ident_ok) && build.is_none_or(ident_ok) && (pre.is_some() || build.is_some())
}

#[cfg(test)]
mod tests;
