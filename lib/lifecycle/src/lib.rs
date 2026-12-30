//! A PROVIDER'S LIFECYCLE AT AN INSTALLATION (provider-concept §2.1c, user
//! 2026-11-06: "it might be activated, installed, suspended, monitored,
//! observed"; ruled: the state is kept per (provider, family), a suspension
//! refuses the runs naming it and holds its schedules, the manifest's
//! `state:` — the code's maturity — is a separate field).
//!
//! What is STORED here is only what an operator or a probe decided:
//!
//! * the DECISION per (provider, family): `active` · `suspended` (a reason,
//!   optionally until when) · `deactivated`; a provider with no record is
//!   active when its part is built in, inactive when it is an external
//!   drop-in until someone activates it;
//! * the LAST PROBE: when, ok or not, what it found;
//! * the NAMES that select it in that family (the contributions' names, the
//!   family's alias, the provider id), so a host asks [`admit`] with the
//!   word it has (`runner: htcondor`, `--vendor ontap`) without reading a
//!   manifest.
//!
//! The rest of the state — available, installed, configured, ready,
//! degraded, uninstalled — is DERIVED by [`effective`] from what the host
//! sees: the part installed, the connections it needs, the probe.
//!
//! Files (AO_DATA: the environment, else `$AO_HOME/config/ao.env`, else
//! /dat/ao): `$AO_DATA/state/prvd/lifecycle.json` (the decisions, written
//! whole through a temporary file) and `$AO_DATA/state/prvd/audit.jsonl`
//! (one line per transition: when, who, family, provider, from, to, why).
//! No file: every built-in provider is active — nothing to read.
//!
//! THE PROGRAMS of an external provider ([`programs`]): activating it records
//! their checksums; a program that differs later is said or refused.
//!
//! UNINSTALLED ([`removal`]): `aoex prvd uninstall` removed the provider's
//! internal components; the record keeps when and by whom, its decision and
//! probe are dropped, and the transition is one audit line.

pub mod notify;
pub mod programs;
pub mod removal;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The operator's decision for a provider in one family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Decision {
    Active,
    Suspended,
    Deactivated,
}

impl Decision {
    pub fn as_str(self) -> &'static str {
        match self {
            Decision::Active => "active",
            Decision::Suspended => "suspended",
            Decision::Deactivated => "deactivated",
        }
    }
}

/// The last probe of a provider in one family.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Probe {
    /// epoch seconds
    pub at: i64,
    pub ok: bool,
    /// what it found missing or failing (empty when ok)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub findings: Vec<String>,
}

/// One (provider, family) record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub family: String,
    pub provider: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision: Option<Decision>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
    /// a suspension ends by itself at this time (epoch seconds)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<i64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub by: String,
    #[serde(default)]
    pub at: i64,
    /// the words that select it in the family (contribution names, alias, id)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub probe: Option<Probe>,
    /// when its internal components were removed here (`aoex prvd
    /// uninstall`, epoch seconds); a later decision or probe clears it
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uninstalled: Option<i64>,
    /// its external programs as they were when it was activated, by the name
    /// the part gives them
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub programs: BTreeMap<String, programs::Program>,
}

impl Record {
    pub fn new(family: &str, provider: &str) -> Record {
        Record { family: family.into(), provider: provider.into(), decision: None, reason: String::new(), until: None, by: String::new(), at: 0, names: Vec::new(), probe: None, uninstalled: None, programs: BTreeMap::new() }
    }
    /// the decision as it holds now: a suspension past its `until` is over
    pub fn decision_now(&self, now: i64) -> Option<Decision> {
        match self.decision {
            Some(Decision::Suspended) if self.until.is_some_and(|u| u <= now) => Some(Decision::Active),
            d => d,
        }
    }
    fn selects(&self, name: &str) -> bool {
        self.provider == name || self.names.iter().any(|n| n == name)
    }
}

/// The decisions of an installation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Store {
    /// key `<family>/<provider>`
    #[serde(default)]
    pub records: BTreeMap<String, Record>,
}

pub fn key(family: &str, provider: &str) -> String {
    format!("{family}/{provider}")
}

/// $AO_DATA: the environment, else `AO_DATA=` in `$AO_HOME/config/ao.env`,
/// else /dat/ao (`fndn_prim::place`; under a test never the live estate).
pub fn data_dir() -> PathBuf {
    fndn_prim::place::Roots::now().data().to_path_buf()
}

pub fn dir(data: &Path) -> PathBuf {
    data.join("state").join("prvd")
}

impl Store {
    pub fn load(data: &Path) -> Result<Store, String> {
        let f = dir(data).join("lifecycle.json");
        match std::fs::read_to_string(&f) {
            Ok(t) => serde_json::from_str(&t).map_err(|e| format!("{}: {e}", f.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Store::default()),
            Err(e) => Err(format!("{}: {e}", f.display())),
        }
    }
    pub fn save(&self, data: &Path) -> Result<(), String> {
        let d = dir(data);
        std::fs::create_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
        let tmp = d.join(".lifecycle.json.tmp");
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, text + "\n").map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, d.join("lifecycle.json")).map_err(|e| format!("{}: {e}", d.display()))
    }
    pub fn get(&self, family: &str, provider: &str) -> Option<&Record> {
        self.records.get(&key(family, provider))
    }
    pub fn entry(&mut self, family: &str, provider: &str) -> &mut Record {
        self.records.entry(key(family, provider)).or_insert_with(|| Record::new(family, provider))
    }
}

/// The verbs that change a decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    Activate,
    Deactivate,
    Suspend,
    Resume,
}

impl Verb {
    pub fn as_str(self) -> &'static str {
        match self {
            Verb::Activate => "activate",
            Verb::Deactivate => "deactivate",
            Verb::Suspend => "suspend",
            Verb::Resume => "resume",
        }
    }
    /// the permission (ao-user's vocabulary) the verb needs
    pub fn permission(self) -> &'static str {
        match self {
            Verb::Resume => "provider-operator",
            _ => "provider-admin",
        }
    }
}

/// One line of the audit trail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditLine {
    pub at: i64,
    pub by: String,
    pub family: String,
    pub provider: String,
    pub verb: String,
    pub from: String,
    pub to: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<i64>,
}

/// What a transition needs to know.
pub struct Change<'a> {
    pub family: &'a str,
    pub provider: &'a str,
    /// the decision it has without a record (built in → active, external → none)
    pub default: Option<Decision>,
    pub names: Vec<String>,
    pub reason: &'a str,
    pub until: Option<i64>,
    pub by: &'a str,
    pub now: i64,
}

/// APPLY A VERB: the new decision stored, one audit line written. Refused:
/// resume of what is not suspended, suspend of what is deactivated, a verb
/// that changes nothing, a suspension without a reason.
pub fn apply(data: &Path, verb: Verb, c: &Change) -> Result<AuditLine, String> {
    let mut st = Store::load(data)?;
    let cur = st.get(c.family, c.provider).and_then(|r| r.decision_now(c.now)).or(c.default);
    let from = cur.map(|d| d.as_str()).unwrap_or("inactive").to_string();
    let to = match (verb, cur) {
        (Verb::Activate, Some(Decision::Active)) => return Err(format!("{} is already active in {}", c.provider, c.family)),
        (Verb::Activate, Some(Decision::Suspended)) => return Err(format!("{} is suspended in {} — resume it", c.provider, c.family)),
        (Verb::Activate, _) => Decision::Active,
        (Verb::Deactivate, Some(Decision::Deactivated)) => return Err(format!("{} is already deactivated in {}", c.provider, c.family)),
        (Verb::Deactivate, None) => return Err(format!("{} is not active in {}", c.provider, c.family)),
        (Verb::Deactivate, _) => Decision::Deactivated,
        (Verb::Suspend, Some(Decision::Active)) => {
            if c.reason.trim().is_empty() {
                return Err("a suspension needs a reason (--reason)".into());
            }
            if c.until.is_some_and(|u| u <= c.now) {
                return Err("--until is in the past".into());
            }
            Decision::Suspended
        }
        (Verb::Suspend, Some(Decision::Suspended)) => return Err(format!("{} is already suspended in {}", c.provider, c.family)),
        (Verb::Suspend, _) => return Err(format!("{} is not active in {} — only an active provider is suspended", c.provider, c.family)),
        (Verb::Resume, Some(Decision::Suspended)) => Decision::Active,
        (Verb::Resume, _) => return Err(format!("{} is not suspended in {}", c.provider, c.family)),
    };
    let r = st.entry(c.family, c.provider);
    r.decision = Some(to);
    r.reason = if to == Decision::Active { String::new() } else { c.reason.to_string() };
    r.until = if to == Decision::Suspended { c.until } else { None };
    r.by = c.by.to_string();
    r.at = c.now;
    r.uninstalled = None;
    if !c.names.is_empty() {
        r.names = c.names.clone();
    }
    st.save(data)?;
    let line = AuditLine { at: c.now, by: c.by.into(), family: c.family.into(), provider: c.provider.into(), verb: verb.as_str().into(), from, to: to.as_str().into(), reason: c.reason.into(), until: c.until };
    audit(data, &line)?;
    if let Some(warn) = notify::send(&line) {
        eprintln!("{warn}");
    }
    Ok(line)
}

/// The programs of an active provider were replaced and are accepted: one
/// line of the audit trail.
pub fn accept(data: &Path, family: &str, provider: &str, by: &str, now: i64) -> Result<AuditLine, String> {
    let line = AuditLine {
        at: now,
        by: by.into(),
        family: family.into(),
        provider: provider.into(),
        verb: Verb::Activate.as_str().into(),
        from: Decision::Active.as_str().into(),
        to: Decision::Active.as_str().into(),
        reason: "its programs as they are now are recorded".into(),
        until: None,
    };
    audit(data, &line)?;
    if let Some(warn) = notify::send(&line) {
        eprintln!("{warn}");
    }
    Ok(line)
}

/// record a probe's result (and the names, so a later admission finds it)
pub fn record_probe(data: &Path, family: &str, provider: &str, names: Vec<String>, probe: Probe, by: &str) -> Result<(), String> {
    let mut st = Store::load(data)?;
    let was = st.get(family, provider).and_then(|r| r.probe.as_ref()).map(|p| p.ok);
    let r = st.entry(family, provider);
    if !names.is_empty() {
        r.names = names;
    }
    let ok = probe.ok;
    let at = probe.at;
    r.probe = Some(probe);
    r.uninstalled = None;
    st.save(data)?;
    // a probe that turns the state (ready ↔ degraded) is a transition too
    if was != Some(ok) {
        let (from, to) = match (was, ok) {
            (None, true) => ("unprobed", "ready"),
            (None, false) => ("unprobed", "probe failed"),
            (Some(_), true) => ("probe failed", "ready"),
            (Some(_), false) => ("ready", "probe failed"),
        };
        let line = AuditLine { at, by: by.into(), family: family.into(), provider: provider.into(), verb: "probe".into(), from: from.into(), to: to.into(), reason: String::new(), until: None };
        audit(data, &line)?;
        if let Some(warn) = notify::send(&line) {
            eprintln!("{warn}");
        }
    }
    Ok(())
}

fn audit(data: &Path, line: &AuditLine) -> Result<(), String> {
    use std::io::Write;
    let d = dir(data);
    std::fs::create_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
    let f = d.join("audit.jsonl");
    let mut h = std::fs::OpenOptions::new().create(true).append(true).open(&f).map_err(|e| format!("{}: {e}", f.display()))?;
    h.write_all(format!("{}\n", serde_json::to_string(line).map_err(|e| e.to_string())?).as_bytes()).map_err(|e| format!("{}: {e}", f.display()))
}

/// the audit trail, oldest first (only one provider's / family's when given)
pub fn read_audit(data: &Path, provider: Option<&str>, family: Option<&str>) -> Vec<AuditLine> {
    std::fs::read_to_string(dir(data).join("audit.jsonl"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str::<AuditLine>(l).ok())
        .filter(|l| provider.is_none_or(|p| l.provider == p) && family.is_none_or(|f| l.family == f))
        .collect()
}

/// A REFUSAL: the provider a family may not use now, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Refusal {
    pub family: String,
    pub provider: String,
    pub state: String,
    pub reason: String,
    pub until: Option<i64>,
    pub by: String,
}

impl Refusal {
    /// The refusal's id in prvd's message catalogue
    /// (`specs/msgs/messages.yaml`): `PRVD3100E` suspended, `PRVD3101E`
    /// deactivated, `PRVD3102E` its program changed.
    pub fn id(&self) -> &'static str {
        if self.state == "deactivated" {
            "PRVD3101E"
        } else if self.state == "changed" {
            "PRVD3102E"
        } else {
            "PRVD3100E"
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "provider {} is {} in {}", self.provider, self.state, self.family)?;
        if !self.reason.is_empty() {
            write!(f, ": {}", self.reason)?;
        }
        if let Some(u) = self.until {
            write!(f, " (until {})", iso(u))?;
        }
        if !self.by.is_empty() {
            write!(f, " — by {}", self.by)?;
        }
        Ok(())
    }
}

/// MAY THE FAMILY USE IT NOW? A host asks with the word it selects the
/// provider by (`runner: htcondor` → `htcondor`, `--vendor ontap` →
/// `ontap`, or the provider id). Refused when the operator suspended
/// (still in force) or deactivated it for this family. No decision file,
/// no record, a record of another family: admitted — the host goes on.
/// A decision file that cannot be read refuses nothing either (it says so
/// to the caller through the error branch of [`admit_checked`]).
#[allow(clippy::result_large_err)]
pub fn admit(family: &str, name: &str) -> Result<(), Refusal> {
    admit_in(&data_dir(), family, name, now())
}

#[allow(clippy::result_large_err)]
pub fn admit_in(data: &Path, family: &str, name: &str, now: i64) -> Result<(), Refusal> {
    match admit_checked(data, family, name, now) {
        Ok(r) => r,
        Err(_) => Ok(()),
    }
}

/// [`admit`], the decision file's own error (or a wrong setting) kept apart
pub fn admit_checked(data: &Path, family: &str, name: &str, now: i64) -> Result<Result<(), Refusal>, String> {
    // a setting nobody can read must not open the door
    match programs::OnChange::from_env() {
        Ok(on) => admit_with(data, family, name, now, on),
        Err(m) => admit_with(data, family, name, now, programs::OnChange::Refuse).inspect(|_| eprintln!("prvd: {m}; read as refuse")),
    }
}

/// [`admit_checked`] with what a changed program means.
pub fn admit_with(data: &Path, family: &str, name: &str, now: i64, on: programs::OnChange) -> Result<Result<(), Refusal>, String> {
    let f = dir(data).join("lifecycle.json");
    if !f.is_file() {
        return Ok(Ok(()));
    }
    let st = Store::load(data)?;
    for r in st.records.values().filter(|r| r.family == family && r.selects(name)) {
        if let Some(d @ (Decision::Suspended | Decision::Deactivated)) = r.decision_now(now) {
            return Ok(Err(Refusal { family: family.into(), provider: r.provider.clone(), state: d.as_str().into(), reason: r.reason.clone(), until: if d == Decision::Suspended { r.until } else { None }, by: r.by.clone() }));
        }
        let changed = programs::changes(r);
        if changed.is_empty() {
            continue;
        }
        if on == programs::OnChange::Refuse {
            return Ok(Err(Refusal {
                family: family.into(),
                provider: r.provider.clone(),
                state: "changed".into(),
                reason: format!("{}; `aoex prvd activate --provider {} --family {family}` accepts it", changed.join("; "), r.provider),
                until: None,
                by: String::new(),
            }));
        }
        eprintln!("PRVD3103W provider {} in {family}: {}", r.provider, changed.join("; "));
    }
    Ok(Ok(()))
}

/// THE STATE AT THIS INSTALLATION (§2.1c), derived: what the host sees
/// (installed, the connections it needs configured) with the decision and
/// the last probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Effective {
    Available,
    Installed,
    Configured,
    Ready,
    Active,
    Suspended,
    Degraded,
    Deactivated,
    Uninstalled,
}

impl Effective {
    pub fn as_str(self) -> &'static str {
        match self {
            Effective::Available => "available",
            Effective::Installed => "installed",
            Effective::Configured => "configured",
            Effective::Ready => "ready",
            Effective::Active => "active",
            Effective::Suspended => "suspended",
            Effective::Degraded => "degraded",
            Effective::Deactivated => "deactivated",
            Effective::Uninstalled => "uninstalled",
        }
    }
}

/// `installed`: the part is in the installation; `was_installed`: a record
/// exists of it (a provider decided on and since removed reads
/// `uninstalled`); `configured`: its connections resolve (true when it needs
/// none); `default`: the decision without a record.
pub fn effective(rec: Option<&Record>, installed: bool, configured: bool, default: Option<Decision>, now: i64) -> Effective {
    if !installed {
        return if rec.is_some_and(|r| r.decision.is_some() || r.uninstalled.is_some()) { Effective::Uninstalled } else { Effective::Available };
    }
    let decision = rec.and_then(|r| r.decision_now(now)).or(default);
    let probe_ok = rec.and_then(|r| r.probe.as_ref()).map(|p| p.ok);
    match decision {
        Some(Decision::Deactivated) => Effective::Deactivated,
        Some(Decision::Suspended) => Effective::Suspended,
        Some(Decision::Active) if probe_ok == Some(false) || !configured => Effective::Degraded,
        Some(Decision::Active) => Effective::Active,
        None if !configured => Effective::Installed,
        None => match probe_ok {
            Some(true) => Effective::Ready,
            _ => Effective::Configured,
        },
    }
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// epoch seconds as RFC 3339 UTC (no clock crate)
pub fn iso(t: i64) -> String {
    fndn_prim::time::rfc3339(t)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod prim_place_diff;

/// `iso` before `fndn_prim::time` (the old copy) against the primitive over
/// the shared corpus: the answers differ only by the expected divergences.
#[cfg(test)]
mod civil_differential_iso {
    #[allow(unused_imports)]
    use super::*;

    fn legacy_iso(t: i64) -> String {
        let (d, s) = (t.div_euclid(86_400), t.rem_euclid(86_400));
        // civil from days (Howard Hinnant)
        let z = d + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = if m <= 2 { y + 1 } else { y };
        format!("{y:04}-{m:02}-{day:02}T{:02}:{:02}:{:02}Z", s / 3600, s % 3600 / 60, s % 60)
    }

    #[test]
    fn same_as_before() {
        fndn_prim::fixtures::assert_divergences("civil", "op/prvd lib/lifecycle iso", &fndn_prim::fixtures::unix_seconds(true), |s| legacy_iso(s.parse().unwrap()), |s| super::iso(s.parse().unwrap()), &[]);
    }
}
