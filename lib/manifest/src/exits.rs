//! THE EXIT POINTS (ao-ao/docs/md/user-exits.md §4.1, the basic model).
//!
//! An exit point is a named moment of an activity, at which a user
//! attaches another activity (the attachments are cfgs records,
//! cfgs-lib `exits`). Two classes:
//!
//! - ACTIVITY POINTS exist for every activity of a family without being
//!   declared: `<family>.<activity>.before | after | failed` (the words of
//!   a subcommand join with dots: `prot.restore.drill.before`). The
//!   activities are the command paths of the family's surface spec
//!   (`specs/run/cli/cli.yaml`), the router's own words left out.
//! - STAGE POINTS are declared moments inside a compound activity
//!   (`pkgm.pack.after-seal`).
//!
//! THE FLAT ACTIVITY: a family whose surface is flat — a call names what
//! it works on, no command (`aoex extr db pg …`) — names that activity in
//! its exits file (`flat_activity: extract`). It has the three points like
//! any other (`extr.extract.before`), and a call whose words begin no
//! command of the family is that activity.
//!
//! A family declares (or documents) its points in `specs/exits/*.yaml`:
//! a declared activity point adds documentation, its context fields and
//! `veto: true`; an undeclared one is documented by nothing and never
//! vetoes. [`fleet`] reads every family of a checkout, and
//! [`ExitsCatalogue::to_value`] is the generated fleet catalogue
//! `ao-prvd/specs/catalogs/exits.yaml` (`aoex prvd catalogue --exits true`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{is_kebab, Finding};

/// The moments every activity has.
pub const MOMENTS: &[&str] = &["before", "after", "failed"];

/// The words of a surface that are the router's or a generator's, never
/// an activity of the family (`aoex <family> policy …` is the router's).
pub const NOT_ACTIVITIES: &[&str] = &[
    "help", "policy", "command", "run", "exits", "serve", "gen-man", "gen-specs-cli", "completion", "completions", "version",
];

/// The router's words a family may ALSO have as a command of its own: a
/// family whose surface declares one (migr's `run`, a migration phase) has
/// it as an activity. The router's `run` is never in a surface spec, so a
/// spec that has the word declares it.
pub const OWN_WHEN_DECLARED: &[&str] = &["run"];

/// The engines, whose `run` is the engine running a workflow or a job: its
/// moments are the engine's own run events (`ao.wfen.run.failed`), never
/// exit points (D20) — their `run` stays no activity.
pub const ENGINES: &[&str] = &["wfen", "wlen"];

/// Is the top-level `word` no activity of `family`? `declared`: the
/// family's own surface (its spec, its parser) has the word.
pub fn not_activity(family: &str, word: &str, declared: bool) -> bool {
    NOT_ACTIVITIES.contains(&word) && !(declared && OWN_WHEN_DECLARED.contains(&word) && !ENGINES.contains(&family))
}

/// The fields every point's context carries besides the activity's own
/// parameters (user-exits §4.6): never a parameter name of their own.
pub const RUN_FIELDS: &[&str] = &["outcome", "code", "policy", "command", "card", "run-id", "account"];

/// A family's `specs/exits/<file>.yaml`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ExitFile {
    pub family: String,
    /// the activity of a call that names no command — a flat surface
    /// (`aoex extr db pg …` is `extract`); none: every activity is a command
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flat_activity: Option<String>,
    pub points: Vec<ExitPoint>,
}

/// One context field of a point: what the attached activity receives as
/// `AO_EXIT_<FIELD>`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Field {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub help: String,
    /// what the activity did, told by itself when it ends (how many assets a
    /// discovery found) — a result, so no name of the parameter vocabulary;
    /// only an `after` or `failed` point has one
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub result: bool,
}

/// One exit point.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ExitPoint {
    /// `<family>.<activity>[.<sub>].<moment>`
    pub id: String,
    /// when it fires, for a person
    #[serde(skip_serializing_if = "String::is_empty")]
    pub fires: String,
    /// the context fields, named in the fleet's parameter vocabulary
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub context: BTreeMap<String, Field>,
    /// a synchronous attachment that exits non-zero blocks the activity
    pub veto: bool,
    /// attaching needs four eyes (recorded now; enforced with WP5)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub destructive: bool,
    /// the modes an attachment may choose: sync (async is not built yet)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub modes: Vec<String>,
    /// declared in a family file (false: derived from the surface)
    #[serde(skip)]
    pub declared: bool,
}

/// The parts of a point id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PointId {
    pub family: String,
    /// the command path (`restore`, `restore drill`)
    pub activity: Vec<String>,
    /// before · after · failed · a stage name
    pub moment: String,
}

impl PointId {
    /// `prot.restore.drill.before` → prot, [restore, drill], before.
    pub fn parse(id: &str) -> Result<PointId, String> {
        let words: Vec<&str> = id.split('.').collect();
        if words.len() < 3 {
            return Err(format!("exit point `{id}` is not <family>.<activity>.<moment> (prot.restore.before)"));
        }
        if let Some(w) = words.iter().find(|w| !is_kebab(w)) {
            return Err(format!("exit point `{id}`: `{w}` is not a lowercase kebab word"));
        }
        Ok(PointId {
            family: words[0].to_string(),
            activity: words[1..words.len() - 1].iter().map(|w| w.to_string()).collect(),
            moment: words[words.len() - 1].to_string(),
        })
    }

    pub fn id(&self) -> String {
        format!("{}.{}.{}", self.family, self.activity.join("."), self.moment)
    }

    /// An activity point (before · after · failed), not a stage point.
    pub fn is_activity_point(&self) -> bool {
        MOMENTS.contains(&self.moment.as_str())
    }

    /// May a point at this moment veto? Only one that comes before the
    /// action takes effect: `before`, or a stage whose name says so
    /// (`before-…`, `pre-…`). An `after` or `failed` point never vetoes.
    pub fn may_veto(&self) -> bool {
        self.moment == "before" || self.moment.starts_with("before-") || self.moment.starts_with("pre-")
    }
}

/// The point id of an activity's moment.
pub fn activity_point(family: &str, activity: &[String], moment: &str) -> String {
    format!("{family}.{}.{moment}", activity.join("."))
}

/// A glob over point ids (`*` any run of characters, `?` one).
pub fn glob(pattern: &str, s: &str) -> bool {
    fn m(p: &[char], s: &[char]) -> bool {
        match (p.first(), s.first()) {
            (None, None) => true,
            (Some('*'), _) => m(&p[1..], s) || (!s.is_empty() && m(p, &s[1..])),
            (Some('?'), Some(_)) => m(&p[1..], &s[1..]),
            (Some(a), Some(b)) if a == b => m(&p[1..], &s[1..]),
            _ => false,
        }
    }
    let p: Vec<char> = pattern.chars().collect();
    let s: Vec<char> = s.chars().collect();
    m(&p, &s)
}

impl ExitFile {
    pub fn parse(text: &str, at: &str) -> Result<ExitFile, Finding> {
        serde_yaml::from_str(text).map_err(|e| Finding::error(at, format!("not an exits file: {e}")))
    }
}

/// One family's points: its activities (from the surface spec) and its
/// declared points.
#[derive(Debug, Clone, Default)]
pub struct FamilyExits {
    pub family: String,
    /// the command paths, sorted — and the flat activity, when declared
    pub activities: Vec<Vec<String>>,
    /// the activity of a call that names no command ([`ExitFile::flat_activity`])
    pub flat: Option<String>,
    /// the declared points, by id
    pub declared: BTreeMap<String, ExitPoint>,
    /// the files read
    pub files: Vec<PathBuf>,
}

impl FamilyExits {
    /// Every point of the family: the activity points of every activity
    /// (declared ones carry their declaration) and the stage points.
    pub fn points(&self) -> Vec<ExitPoint> {
        let mut out: BTreeMap<String, ExitPoint> = BTreeMap::new();
        for a in &self.activities {
            for m in MOMENTS {
                let id = activity_point(&self.family, a, m);
                out.insert(id.clone(), ExitPoint { id, modes: vec!["sync".into()], ..Default::default() });
            }
        }
        for (id, p) in &self.declared {
            out.insert(id.clone(), p.clone());
        }
        out.into_values().collect()
    }

    /// One point by id (activity or stage), if the family has it.
    pub fn point(&self, id: &str) -> Option<ExitPoint> {
        if let Some(p) = self.declared.get(id) {
            return Some(p.clone());
        }
        let pid = PointId::parse(id).ok()?;
        (pid.family == self.family && pid.is_activity_point() && self.activities.contains(&pid.activity))
            .then(|| ExitPoint { id: id.to_string(), modes: vec!["sync".into()], ..Default::default() })
    }

    /// The activity a call names: the longest command path that `words`
    /// (the call's leading words) starts with.
    ///
    /// A FLAT SURFACE: a call whose words begin no command is the flat
    /// activity, when the family declares one — never a call without words,
    /// and never one whose first word is the router's or a generator's.
    pub fn activity_of(&self, words: &[String]) -> Option<Vec<String>> {
        let flat = || {
            let first = words.first()?;
            let name = self.flat.as_ref()?;
            (!NOT_ACTIVITIES.contains(&first.as_str())).then(|| vec![name.clone()])
        };
        self.activities.iter().filter(|a| words.starts_with(a)).max_by_key(|a| a.len()).cloned().or_else(flat)
    }

    /// Take a file's flat activity: findings when it is no kebab word, a
    /// router's word, a command of the family already, or a second one.
    fn take_flat(&mut self, x: &ExitFile, at: &str) -> Vec<Finding> {
        let Some(name) = x.flat_activity.as_ref() else { return Vec::new() };
        let own = vec![name.clone()];
        let why = if !is_kebab(name) {
            Some("is not a lowercase kebab word".to_string())
        } else if NOT_ACTIVITIES.contains(&name.as_str()) {
            Some("is a word of the router".to_string())
        } else if self.flat.as_ref().is_some_and(|f| f != name) {
            Some(format!("is a second one (the family's is `{}`)", self.flat.as_deref().unwrap_or("")))
        } else if self.flat.is_none() && self.activities.contains(&own) {
            Some(format!("is a command of {} already — a flat activity names the call that names no command", self.family))
        } else {
            None
        };
        if let Some(why) = why {
            return vec![Finding::error(at, format!("flat_activity `{name}` {why}"))];
        }
        if self.flat.is_none() {
            self.flat = Some(name.clone());
            self.activities.push(own);
            self.activities.sort();
        }
        Vec::new()
    }

    /// Read the declared points of `dir`'s `specs/exits/*.yaml` (findings
    /// for what does not read or break the rules; `vocabulary` = the
    /// fleet's parameter names, upper snake, None = not checked).
    pub fn read_declared(&mut self, exits_dir: &Path, vocabulary: Option<&BTreeSet<String>>) -> Vec<Finding> {
        let mut f = Vec::new();
        let mut files: Vec<PathBuf> = std::fs::read_dir(exits_dir)
            .map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "yaml")).collect())
            .unwrap_or_default();
        files.sort();
        for file in files {
            let at = file.display().to_string();
            let parsed = std::fs::read_to_string(&file).map_err(|e| Finding::error(&at, format!("unreadable: {e}"))).and_then(|t| ExitFile::parse(&t, &at));
            match parsed {
                Ok(x) => {
                    // the flat activity first: the file's points may be its own
                    f.extend(self.take_flat(&x, &at));
                    f.extend(self.validate(&x, &at, vocabulary));
                    for mut p in x.points {
                        p.declared = true;
                        if p.modes.is_empty() {
                            p.modes = vec!["sync".into()];
                        }
                        self.declared.insert(p.id.clone(), p);
                    }
                }
                Err(e) => f.push(e),
            }
            self.files.push(file);
        }
        f
    }

    /// THE RULES OF A FAMILY FILE (the gate): the family is the file's;
    /// an id is `<family>.<activity>.<moment>` of an activity the surface
    /// has; only a moment before the action vetoes; modes are sync;
    /// context fields are named in the parameter vocabulary (or the
    /// activity's own parameters), lowercase kebab; no id twice.
    pub fn validate(&self, x: &ExitFile, at: &str, vocabulary: Option<&BTreeSet<String>>) -> Vec<Finding> {
        let mut f = Vec::new();
        if x.family != self.family {
            f.push(Finding::error(at, format!("found in family {} but declares family `{}`", self.family, x.family)));
        }
        let mut seen = BTreeSet::new();
        for p in &x.points {
            if !seen.insert(p.id.clone()) || self.declared.contains_key(&p.id) {
                f.push(Finding::error(at, format!("exit point `{}` declared twice", p.id)));
            }
            let pid = match PointId::parse(&p.id) {
                Ok(pid) => pid,
                Err(e) => {
                    f.push(Finding::error(at, e));
                    continue;
                }
            };
            if pid.family != self.family {
                f.push(Finding::error(at, format!("exit point `{}` is not a point of {} — a family declares only <family>.<activity>.<moment>", p.id, self.family)));
            }
            if !self.activities.is_empty() && !self.activities.contains(&pid.activity) {
                f.push(Finding::error(at, format!("exit point `{}`: `{}` is not an activity of {} (its specs/run/cli/cli.yaml)", p.id, pid.activity.join(" "), self.family)));
            }
            if p.veto && !pid.may_veto() {
                f.push(Finding::error(at, format!("exit point `{}`: only a point before the action vetoes (before, before-…, pre-…) — an {} point never does", p.id, pid.moment)));
            }
            if p.fires.trim().is_empty() {
                f.push(Finding::error(at, format!("exit point `{}`: `fires` is required (when it fires, for a person)", p.id)));
            }
            for m in &p.modes {
                if m != "sync" {
                    f.push(Finding::error(at, format!("exit point `{}`: mode `{m}` — only sync is built (async exits come with the engine's firing)", p.id)));
                }
            }
            for (k, field) in &p.context {
                if !is_kebab(k) {
                    f.push(Finding::error(at, format!("exit point `{}`: context field `{k}` is not lowercase kebab", p.id)));
                    continue;
                }
                if field.result {
                    if !matches!(pid.moment.as_str(), "after" | "failed") {
                        f.push(Finding::error(at, format!("exit point `{}`: context field `{k}` is a result — before the activity there is none", p.id)));
                    }
                    continue;
                }
                let upper = k.to_ascii_uppercase().replace('-', "_");
                if let Some(v) = vocabulary {
                    if !RUN_FIELDS.contains(&k.as_str()) && !v.contains(&upper) {
                        f.push(Finding::error(at, format!("exit point `{}`: context field `{k}` is not in the parameter vocabulary (ao-ao/specs/params/params.yaml {upper}) — name it as the activity's parameter", p.id)));
                    }
                }
            }
        }
        f
    }
}

/// The router's policy commands, verb first, that a surface spec carries
/// beside the family's (`set | get policy`, `seed policies`): never an
/// activity — as `policy` is not.
pub const ROUTER_PATHS: &[[&str; 2]] = &[["set", "policy"], ["get", "policy"], ["seed", "policies"]];

/// Is `path` (or, for one word, every command under it) the router's?
fn router_path(path: &[String], node: &serde_yaml::Value) -> bool {
    let is = |a: &str, b: &str| ROUTER_PATHS.iter().any(|p| p[0] == a && p[1] == b);
    match path {
        [a, b] => is(a, b),
        [a] => node.get("commands").and_then(|c| c.as_mapping()).is_some_and(|m| !m.is_empty() && m.keys().all(|k| k.as_str().is_some_and(|b| is(a, b)))),
        _ => false,
    }
}

/// The activities of a surface spec (`specs/run/cli/cli.yaml`): every
/// command path below the root, hidden ones and the router's words and
/// commands ([`ROUTER_PATHS`]) left out.
pub fn activities_of_spec(yaml: &str) -> Result<Vec<Vec<String>>, String> {
    let v: serde_yaml::Value = serde_yaml::from_str(yaml).map_err(|e| format!("not a surface spec: {e}"))?;
    let mut out = Vec::new();
    let family = v.get("family").and_then(|f| f.as_str()).unwrap_or("").to_string();
    fn walk(family: &str, node: Option<&serde_yaml::Value>, path: &[String], out: &mut Vec<Vec<String>>) {
        let Some(m) = node.and_then(|n| n.as_mapping()) else { return };
        for (k, v) in m {
            let Some(k) = k.as_str() else { continue };
            // a word in the spec is the family's own: the router's `run`
            // is never written there
            if path.is_empty() && not_activity(family, k, true) {
                continue;
            }
            if v.get("hidden").and_then(|h| h.as_bool()) == Some(true) || v.get("hide").and_then(|h| h.as_bool()) == Some(true) {
                continue;
            }
            let mut p = path.to_vec();
            p.push(k.to_string());
            if router_path(&p, v) {
                continue;
            }
            out.push(p.clone());
            walk(family, v.get("commands"), &p, out);
        }
    }
    walk(&family, v.get("commands"), &[], &mut out);
    out.sort();
    Ok(out)
}

/// One family read from its tree (`<dir>/specs`): the surface spec's
/// activities and the declared points.
pub fn read_family(family: &str, specs: &Path, vocabulary: Option<&BTreeSet<String>>) -> (FamilyExits, Vec<Finding>) {
    let mut fx = FamilyExits { family: family.to_string(), ..Default::default() };
    let mut f = Vec::new();
    let cli = specs.join("run/cli/cli.yaml");
    if let Ok(t) = std::fs::read_to_string(&cli) {
        match activities_of_spec(&t) {
            Ok(a) => fx.activities = a,
            Err(e) => f.push(Finding::error(cli.display().to_string(), e)),
        }
    }
    let exits = specs.join("exits");
    if exits.is_dir() && fx.activities.is_empty() {
        f.push(Finding::error(exits.display().to_string(), format!("{family} declares exit points but has no surface spec (specs/run/cli/cli.yaml) to check them against")));
    }
    f.extend(fx.read_declared(&exits, vocabulary));
    (fx, f)
}

/// The fleet's parameter names (`ao-ao/specs/params/params.yaml`
/// `parameters:`), None when the file is not there.
pub fn vocabulary(params_yaml: &Path) -> Option<BTreeSet<String>> {
    let t = std::fs::read_to_string(params_yaml).ok()?;
    let v: serde_yaml::Value = serde_yaml::from_str(&t).ok()?;
    Some(v.get("parameters")?.as_mapping()?.keys().filter_map(|k| k.as_str().map(str::to_string)).collect())
}

/// The fleet's points: every family of a checkout.
#[derive(Debug, Clone, Default)]
pub struct ExitsCatalogue {
    pub families: Vec<FamilyExits>,
    pub findings: Vec<Finding>,
}

/// The families that never leave (ao's `specs/catalogs/open-closed.yaml`,
/// `set: not-shipped`: ptnt, corp): a shipped catalogue never names them,
/// so it reads the same on a fleet with and without their checkouts.
pub fn not_shipped(root: &Path) -> BTreeSet<String> {
    let path = crate::catalogue::ao_dir(root).join("specs/catalogs/open-closed.yaml");
    let Ok(text) = std::fs::read_to_string(path) else { return BTreeSet::new() };
    let Ok(doc) = serde_yaml::from_str::<serde_yaml::Value>(&text) else { return BTreeSet::new() };
    doc.get("families")
        .and_then(|f| f.as_sequence())
        .into_iter()
        .flatten()
        .filter(|f| f.get("set").and_then(|s| s.as_str()) == Some("not-shipped"))
        .filter_map(|f| f.get("family").and_then(|s| s.as_str()).map(str::to_string))
        .collect()
}

/// Read a checkout of the fleet: every family directory under `root`
/// that has a surface spec or declares exits.
pub fn fleet(root: &Path) -> ExitsCatalogue {
    let vocab = vocabulary(&fndn_prim::place::vocabulary_in(&crate::catalogue::ao_dir(root)));
    let never_shipped = not_shipped(root);
    let mut cat = ExitsCatalogue::default();
    for dir in crate::catalogue::checkout_dirs(root) {
        let Some(family) = crate::catalogue::checkout_family(&dir) else { continue };
        if !is_kebab(&family) || never_shipped.contains(&family) {
            continue;
        }
        let specs = dir.join("specs");
        if !specs.join("run/cli/cli.yaml").is_file() && !specs.join("exits").is_dir() {
            continue;
        }
        let (fx, f) = read_family(&family, &specs, vocab.as_ref());
        cat.findings.extend(f);
        cat.families.push(fx);
    }
    cat
}

impl ExitsCatalogue {
    /// The catalogue as data (the generated `specs/catalogs/exits.yaml`):
    /// per family its activities (each has the points before · after ·
    /// failed) and its declared points. Paths relative to `base`.
    pub fn to_value(&self, base: Option<&Path>) -> Value {
        let rel = |p: &Path| base.and_then(|b| p.strip_prefix(b).ok()).unwrap_or(p).display().to_string();
        let mut fams = serde_json::Map::new();
        for fx in &self.families {
            let points: Vec<&ExitPoint> = fx.declared.values().collect();
            fams.insert(
                fx.family.clone(),
                json!({
                    "files": fx.files.iter().map(|p| rel(p)).collect::<Vec<_>>(),
                    "activities": fx.activities.iter().map(|a| a.join(" ")).collect::<Vec<_>>(),
                    "points": points,
                }),
            );
        }
        json!({ "moments": MOMENTS, "families": fams })
    }

    pub fn family(&self, family: &str) -> Option<&FamilyExits> {
        self.families.iter().find(|f| f.family == family)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEC: &str = "family: prot\ncommands:\n  policy: {}\n  backup: {}\n  restore:\n    commands:\n      fs: {}\n      plan: {}\n  secret:\n    hidden: true\n";

    fn prot() -> FamilyExits {
        FamilyExits { family: "prot".into(), activities: activities_of_spec(SPEC).unwrap(), ..Default::default() }
    }

    #[test]
    fn activities_leave_out_the_routers_words_and_hidden_commands() {
        let a: Vec<String> = prot().activities.iter().map(|a| a.join(" ")).collect();
        assert_eq!(a, ["backup", "restore", "restore fs", "restore plan"]);
    }

    /// The router's commands verb first are no activities; a verb with
    /// commands of the family's beside them is.
    #[test]
    fn the_routers_verb_first_commands_are_no_activities() {
        let spec = "family: disc\ncommands:\n  set:\n    commands:\n      policy: {}\n  get:\n    commands:\n      policy: {}\n      asset: {}\n  seed:\n    commands:\n      policies: {}\n";
        let a: Vec<String> = activities_of_spec(spec).unwrap().iter().map(|a| a.join(" ")).collect();
        assert_eq!(a, ["get", "get asset"]);
    }

    /// A family's own `run` (migr's migration phase) is an activity: the
    /// router's `run` is never in a spec; the other router words stay out.
    #[test]
    fn a_run_the_family_declares_is_an_activity() {
        let spec = "family: migr\ncommands:\n  run: {}\n  policy: {}\n  exits: {}\n  plan:\n    commands:\n      create: {}\n";
        let a: Vec<String> = activities_of_spec(spec).unwrap().iter().map(|a| a.join(" ")).collect();
        assert_eq!(a, ["plan", "plan create", "run"]);
        assert!(not_activity("migr", "run", false) && !not_activity("migr", "run", true));
        assert!(not_activity("wfen", "run", true), "an engine's run is its run events (D20)");
        assert!(not_activity("migr", "policy", true) && !not_activity("migr", "backup", false));
    }

    #[test]
    fn every_activity_has_three_points() {
        let ids: Vec<String> = prot().points().into_iter().map(|p| p.id).collect();
        assert_eq!(ids.len(), 12);
        assert!(ids.contains(&"prot.restore.fs.failed".to_string()));
        assert!(prot().point("prot.backup.after").is_some_and(|p| !p.veto && !p.declared));
        assert!(prot().point("prot.nothing.after").is_none());
        assert!(prot().point("pkgm.backup.after").is_none());
    }

    #[test]
    fn the_call_names_its_longest_activity() {
        let w = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(prot().activity_of(&w("restore fs")), Some(w("restore fs")));
        assert_eq!(prot().activity_of(&w("restore")), Some(w("restore")));
        assert_eq!(prot().activity_of(&w("nothing")), None);
    }

    #[test]
    fn ids_parse_and_veto_only_before() {
        let p = PointId::parse("prot.restore.drill.before").unwrap();
        assert_eq!((p.family.as_str(), p.activity.join(" "), p.moment.as_str()), ("prot", "restore drill".into(), "before"));
        assert!(p.may_veto());
        assert!(!PointId::parse("prot.backup.after").unwrap().may_veto());
        assert!(PointId::parse("prot.backup").is_err());
        assert!(PointId::parse("prot.Backup.after").is_err());
    }

    #[test]
    fn a_family_file_is_checked() {
        let fx = prot();
        let vocab: BTreeSet<String> = ["SOURCE", "TARGET"].iter().map(|s| s.to_string()).collect();
        let good = ExitFile::parse("family: prot\npoints:\n- id: prot.restore.before\n  fires: before a restore\n  veto: true\n  context: {source: {help: the chain}, outcome: {}}\n", "f").unwrap();
        assert!(fx.validate(&good, "f", Some(&vocab)).is_empty(), "{:?}", fx.validate(&good, "f", Some(&vocab)));
        let bad = ExitFile::parse(
            "family: prot\npoints:\n- id: prot.backup.after\n  fires: x\n  veto: true\n- id: prot.nope.before\n  fires: x\n- id: pkgm.pack.after\n  fires: x\n- id: prot.backup.before\n  context: {frobnicate: {}}\n  modes: [async]\n",
            "f",
        )
        .unwrap();
        let msgs: Vec<String> = fx.validate(&bad, "f", Some(&vocab)).into_iter().map(|f| f.message).collect();
        for want in ["never does", "not an activity of prot", "not a point of prot", "`fires` is required", "parameter vocabulary", "only sync"] {
            assert!(msgs.iter().any(|m| m.contains(want)), "{want}: {msgs:#?}");
        }
        let result = ExitFile::parse("family: prot\npoints:\n- id: prot.backup.after\n  fires: x\n  context: {written: {result: true}}\n- id: prot.backup.before\n  fires: x\n  context: {written: {result: true}}\n", "f").unwrap();
        let msgs: Vec<String> = fx.validate(&result, "f", Some(&vocab)).into_iter().map(|f| f.message).collect();
        assert!(msgs.len() == 1 && msgs[0].contains("prot.backup.before") && msgs[0].contains("is a result"), "{msgs:#?}");
        assert!(ExitFile::parse("family: prot\npoints:\n- id: x\n  vetoo: true\n", "f").is_err(), "an unknown key is refused");
    }

    /// A FLAT SURFACE (extr: `aoex extr db pg …`): the exits file names the
    /// activity of a call that names no command; it has its three points,
    /// its declared `before` may veto, a command of the family stays its
    /// own activity, and a router's word is never the flat activity.
    #[test]
    fn a_flat_surface_names_its_activity_in_the_exits_file() {
        let d = tempfile::tempdir().unwrap();
        let specs = d.path().join("extr/specs");
        std::fs::create_dir_all(specs.join("run/cli")).unwrap();
        std::fs::create_dir_all(specs.join("exits")).unwrap();
        std::fs::write(specs.join("run/cli/cli.yaml"), "family: extr\ncommands:\n  view: {}\n  hook: {}\n").unwrap();
        std::fs::write(specs.join("exits/exits.yaml"), "family: extr\nflat_activity: extract\npoints:\n- id: extr.extract.before\n  fires: before an extract reads its source\n  veto: true\n").unwrap();
        let (fx, f) = read_family("extr", &specs, None);
        assert!(f.is_empty(), "{f:?}");
        assert_eq!(fx.flat.as_deref(), Some("extract"));
        let w = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(fx.activity_of(&w("db pg")), Some(w("extract")));
        assert_eq!(fx.activity_of(&w("objstor walker s3")), Some(w("extract")));
        assert_eq!(fx.activity_of(&w("view")), Some(w("view")), "a command is its own activity");
        assert_eq!(fx.activity_of(&w("exits list")), None, "the router's word is no extract");
        assert_eq!(fx.activity_of(&[]), None, "a call without words is none");
        assert!(fx.point("extr.extract.before").is_some_and(|p| p.veto && p.declared));
        assert!(fx.point("extr.extract.failed").is_some_and(|p| !p.veto && !p.declared));
        assert_eq!(fx.points().len(), 9, "view, hook and extract, three points each");
        // the catalogue of a fleet carries it as an activity
        let cat = fleet(d.path());
        assert!(cat.findings.is_empty(), "{:?}", cat.findings);
        assert!(cat.family("extr").unwrap().activities.contains(&w("extract")));
        // without the declaration nothing changes: a call naming no command is no activity
        assert_eq!(prot().activity_of(&w("db pg")), None);
    }

    #[test]
    fn a_flat_activity_is_checked() {
        let mut fx = FamilyExits { family: "extr".into(), activities: vec![vec!["view".into()]], ..Default::default() };
        let file = |name: &str| ExitFile::parse(&format!("family: extr\nflat_activity: {name}\n"), "f").unwrap();
        for (name, want) in [("view", "is a command of extr already"), ("exits", "word of the router"), ("Extract", "not a lowercase kebab word")] {
            let msgs: Vec<String> = fx.take_flat(&file(name), "f").into_iter().map(|f| f.message).collect();
            assert!(msgs.iter().any(|m| m.contains(want)), "{name}: {msgs:?}");
            assert_eq!(fx.flat, None);
        }
        assert!(fx.take_flat(&file("extract"), "f").is_empty());
        assert!(fx.take_flat(&file("extract"), "g").is_empty(), "the same name in a second file is the same activity");
        let msgs: Vec<String> = fx.take_flat(&file("pull"), "g").into_iter().map(|f| f.message).collect();
        assert!(msgs.iter().any(|m| m.contains("is a second one")), "{msgs:?}");
        assert_eq!(fx.activities, vec![vec!["extract".to_string()], vec!["view".to_string()]]);
    }

    #[test]
    fn globs() {
        assert!(glob("*.restore.before", "prot.restore.before"));
        assert!(glob("prot restore*", "prot restore fs"));
        assert!(!glob("prot.backup.*", "prot.restore.before"));
        assert!(glob("prod-?", "prod-1"));
    }

    #[test]
    fn a_fleet_reads_and_generates() {
        let d = tempfile::tempdir().unwrap();
        let fam = d.path().join("prot/specs");
        std::fs::create_dir_all(fam.join("run/cli")).unwrap();
        std::fs::create_dir_all(fam.join("exits")).unwrap();
        std::fs::write(fam.join("run/cli/cli.yaml"), SPEC).unwrap();
        std::fs::write(fam.join("exits/restore.yaml"), "family: prot\npoints:\n- id: prot.restore.before\n  fires: before a restore\n  veto: true\n").unwrap();
        let cat = fleet(d.path());
        assert!(cat.findings.is_empty(), "{:?}", cat.findings);
        let v = cat.to_value(Some(d.path()));
        assert_eq!(v["families"]["prot"]["points"][0]["id"], "prot.restore.before");
        assert_eq!(v["families"]["prot"]["files"][0], "prot/specs/exits/restore.yaml");
        assert!(cat.family("prot").unwrap().point("prot.restore.before").unwrap().veto);
    }
}
