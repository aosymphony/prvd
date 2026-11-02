//! THE EVENT-TYPE CATALOGUE (scheduling design §3.5, WP2; D15, D20).
//!
//! Every family declares the CloudEvents types it publishes in
//! `specs/events/*.yaml`: the type (`ao.<family>.<noun>.<verb>`), the
//! source pattern, what the subject is, the extensions it sets, a JSON
//! schema of its data and an example (a CloudEvent 1.0 in the JSON
//! format). A type of the ingress or of every family (`ao.webhook.received`,
//! `ao.{family}.message`) is declared `shared: true` by the family that
//! hosts it; `families: all` lets `{family}` stand for every family's code.
//!
//! The USER-EXIT POINTS are event types too (D20): every point of the
//! exit catalogue (`specs/catalogs/exits.yaml`) is the type
//! `ao.<point id>` (`ao.prot.restore.drill.before`), published after the
//! synchronous exit has run. The catalogue names that rule and the exit
//! catalogue it reads, rather than repeating thousands of points; a family
//! may not declare a type that IS an exit point.
//!
//! [`fleet`] reads a checkout, [`EventsCatalogue::to_value`] is the
//! generated `ao-prvd/specs/catalogs/events.yaml` (`aoex prvd catalogue
//! --events`, `--check` fails when it is stale).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{is_kebab, Finding};

/// The context attributes of CloudEvents 1.0: never an extension's name.
pub const CONTEXT_ATTRIBUTES: &[&str] = &["specversion", "id", "source", "type", "subject", "time", "datacontenttype", "dataschema"];

/// The extensions AO sets (§3.1), with their CloudEvents type and meaning.
pub const EXTENSIONS: &[(&str, &str, &str)] = &[
    ("aoestate", "string", "the estate it was published in"),
    ("aofamily", "string", "the family that published it"),
    ("aonode", "string", "the node it was published on"),
    ("aorun", "string", "the run it is about"),
    ("aoodate", "string", "the run's order date (ODAT)"),
    ("aotrigger", "string", "the trigger that delivered it"),
    ("aoseverity", "string", "a message's severity: I · W · E · S"),
    ("aoaccount", "string", "the account that published it (the ingress authentication)"),
    ("aoseq", "integer", "the bus sequence number"),
    ("aocorrelation", "string", "a net's correlation key (BPMN messages)"),
    ("aoreplay", "boolean", "replayed (never on a first delivery)"),
    ("aodeadreason", "string", "why it was dead-lettered"),
    ("aoattempts", "integer", "how often its delivery was tried"),
    ("traceparent", "string", "Distributed Tracing extension: the run's trace"),
    ("tracestate", "string", "Distributed Tracing extension"),
    ("partitionkey", "string", "Partitioning extension (provider backends that partition)"),
    ("dataref", "uri-reference", "Dataref extension: a payload over 64 KiB, by reference"),
];

/// A family's `specs/events/<file>.yaml`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EventFile {
    pub family: String,
    pub types: Vec<EventType>,
}

/// One declared event type.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EventType {
    #[serde(rename = "type")]
    pub ty: String,
    pub description: String,
    /// the source pattern (`/ao/{estate}/{host}/wfen/daemon`)
    pub source: String,
    /// what the subject is
    pub subject: String,
    /// the extensions it sets
    pub extensions: Vec<String>,
    /// a JSON schema of `data`
    pub data: Value,
    /// a CloudEvent 1.0 in the JSON format
    pub example: Value,
    /// a type of the ingress or of every family, hosted by this family
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub shared: bool,
    /// the family that publishes it, when not the declaring one
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publisher: Option<String>,
    /// `all`: `{family}` stands for every family's code
    #[serde(skip_serializing_if = "Option::is_none")]
    pub families: Option<String>,
}

/// An extension name: lower-case letters and digits, at most 20, not a
/// context attribute's.
pub fn check_extension_name(n: &str) -> Result<(), String> {
    if n.is_empty() || !n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()) {
        return Err(format!("extension `{n}`: lower-case letters and digits"));
    }
    if n.len() > 20 {
        return Err(format!("extension `{n}`: longer than 20 characters"));
    }
    if CONTEXT_ATTRIBUTES.contains(&n) || n == "data" {
        return Err(format!("extension `{n}`: a context attribute's name"));
    }
    Ok(())
}

/// The AO type name: `ao.` and two or more lower-case kebab segments;
/// `{family}` may stand for one segment when the type is for every family.
pub fn check_type(t: &str, placeholders: bool) -> Result<(), String> {
    let Some(rest) = t.strip_prefix("ao.") else {
        return Err(format!("type `{t}`: ao.<family>.<noun>.<verb>"));
    };
    let segs: Vec<&str> = rest.split('.').collect();
    if segs.len() < 2 {
        return Err(format!("type `{t}`: at least two segments after `ao.`"));
    }
    for s in segs {
        let ph = s == "{family}";
        if ph && !placeholders {
            return Err(format!("type `{t}`: `{{family}}` only with `families: all`"));
        }
        if !ph && !(is_kebab(s) || (!s.is_empty() && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') && !s.starts_with('-'))) {
            return Err(format!("type `{t}`: `{s}` is not a lower-case kebab word"));
        }
    }
    Ok(())
}

/// Does a concrete type match a declared one (`{family}` = one segment)?
pub fn type_matches(declared: &str, ty: &str) -> bool {
    let d: Vec<&str> = declared.split('.').collect();
    let t: Vec<&str> = ty.split('.').collect();
    d.len() == t.len() && d.iter().zip(&t).all(|(a, b)| a == b || *a == "{family}")
}

/// Check one declared type of `family` (found in `at`).
pub fn check_type_decl(family: &str, e: &EventType, at: &str) -> Vec<Finding> {
    let mut f = Vec::new();
    let all = e.families.as_deref() == Some("all");
    if let Some(x) = &e.families {
        if x != "all" {
            f.push(Finding::error(at, format!("{}: families: all (or none)", e.ty)));
        }
    }
    if let Err(m) = check_type(&e.ty, all) {
        f.push(Finding::error(at, m));
        return f;
    }
    let owner = e.ty.split('.').nth(1).unwrap_or_default();
    if !e.shared && owner != family {
        f.push(Finding::error(at, format!("{}: a family declares its own types (ao.{family}.…) — or says `shared: true`", e.ty)));
    }
    if e.description.trim().is_empty() || e.source.trim().is_empty() || e.subject.trim().is_empty() {
        f.push(Finding::error(at, format!("{}: description, source and subject are required", e.ty)));
    }
    for x in &e.extensions {
        if let Err(m) = check_extension_name(x) {
            f.push(Finding::error(at, format!("{}: {m}", e.ty)));
        }
    }
    if !e.data.is_object() {
        f.push(Finding::error(at, format!("{}: data is a JSON schema (an object)", e.ty)));
    }
    // the example: a CloudEvent of this type, with the declared extensions
    let ex = &e.example;
    let Some(m) = ex.as_object() else {
        f.push(Finding::error(at, format!("{}: example is a CloudEvent in the JSON format", e.ty)));
        return f;
    };
    if m.get("specversion").and_then(Value::as_str) != Some("1.0") {
        f.push(Finding::error(at, format!("{}: example specversion 1.0", e.ty)));
    }
    for k in ["id", "source", "type"] {
        if m.get(k).and_then(Value::as_str).is_none_or(str::is_empty) {
            f.push(Finding::error(at, format!("{}: example `{k}` is required", e.ty)));
        }
    }
    if let Some(t) = m.get("type").and_then(Value::as_str) {
        if !type_matches(&e.ty, t) {
            f.push(Finding::error(at, format!("{}: example type `{t}` is not this type", e.ty)));
        }
    }
    for k in m.keys() {
        if CONTEXT_ATTRIBUTES.contains(&k.as_str()) || k == "data" || k == "data_base64" {
            continue;
        }
        if !e.extensions.contains(k) {
            f.push(Finding::error(at, format!("{}: example extension `{k}` is not declared in extensions", e.ty)));
        }
    }
    if let (Some(req), Some(d)) = (e.data.get("required").and_then(Value::as_array), m.get("data")) {
        for r in req.iter().filter_map(Value::as_str) {
            if d.get(r).is_none() {
                f.push(Finding::error(at, format!("{}: example data lacks `{r}` (required by its schema)", e.ty)));
            }
        }
    }
    f
}

/// One family's declarations: `<specs>/events/*.yaml`.
pub fn read_family(family: &str, specs: &Path) -> (Vec<(EventType, PathBuf)>, Vec<Finding>) {
    let (mut out, mut f) = (Vec::new(), Vec::new());
    let mut files: Vec<PathBuf> = std::fs::read_dir(specs.join("events")).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().and_then(|x| x.to_str()) == Some("yaml")).collect()).unwrap_or_default();
    files.sort();
    for p in files {
        let at = p.display().to_string();
        let ef: EventFile = match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| serde_yaml::from_str(&t).map_err(|e| e.to_string())) {
            Ok(x) => x,
            Err(e) => {
                f.push(Finding::error(&at, e));
                continue;
            }
        };
        if ef.family != family {
            f.push(Finding::error(&at, format!("family `{}`: the file is in the family {family}", ef.family)));
        }
        for t in ef.types {
            f.extend(check_type_decl(family, &t, &at));
            out.push((t, p.clone()));
        }
    }
    (out, f)
}

/// The fleet's event types.
#[derive(Debug, Default)]
pub struct EventsCatalogue {
    /// type → (declaring family, file, declaration)
    pub types: BTreeMap<String, (String, PathBuf, EventType)>,
    pub findings: Vec<Finding>,
}

/// Read every `ao-*` directory of a checkout.
pub fn fleet(root: &Path) -> EventsCatalogue {
    let mut cat = EventsCatalogue::default();
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
    dirs.sort();
    for dir in dirs {
        let Some(family) = dir.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_prefix("ao-")).map(str::to_string) else { continue };
        let (types, f) = read_family(&family, &dir.join("specs"));
        cat.findings.extend(f);
        for (t, p) in types {
            if let Some((other, op, _)) = cat.types.get(&t.ty) {
                cat.findings.push(Finding::error(p.display().to_string(), format!("{}: declared already by {other} ({})", t.ty, op.display())));
                continue;
            }
            cat.types.insert(t.ty.clone(), (family.clone(), p, t));
        }
    }
    cat
}

impl EventsCatalogue {
    /// D20: no declared type may BE an exit point (`ao.<point id>`).
    pub fn check_exits(&mut self, exits: &crate::exits::ExitsCatalogue) {
        for fx in &exits.families {
            for p in fx.points() {
                let ty = format!("ao.{}", p.id);
                if let Some((fam, file, _)) = self.types.get(&ty) {
                    self.findings.push(Finding::error(file.display().to_string(), format!("{ty}: the exit point {} of {fam} is this event type already (D20)", p.id)));
                }
            }
        }
    }

    /// The generated catalogue.
    pub fn to_value(&self, base: Option<&Path>) -> Value {
        let rel = |p: &Path| base.and_then(|b| p.strip_prefix(b).ok()).unwrap_or(p).display().to_string();
        let ext: Vec<Value> = EXTENSIONS.iter().map(|(n, t, m)| json!({"name": n, "type": t, "meaning": m})).collect();
        let mut types = serde_json::Map::new();
        for (ty, (fam, file, t)) in &self.types {
            let mut v = serde_json::to_value(t).unwrap_or(Value::Null);
            if let Some(o) = v.as_object_mut() {
                o.remove("type");
                o.insert("family".into(), json!(fam));
                o.insert("file".into(), json!(rel(file)));
            }
            types.insert(ty.clone(), v);
        }
        json!({
            "extensions": ext,
            "types": types,
            "exits": {
                "type": "ao.<exit point id>",
                "example": "ao.prot.restore.drill.before",
                "points": "every point of specs/catalogs/exits.yaml (the activity points <family>.<activity>.before | after | failed and the declared stage points)",
                "published": "after the synchronous exit has run, never instead of it (D20)",
                "source": "/ao/{estate}/{host}/{family}",
                "subject": "the run id",
                "extensions": ["aoestate", "aofamily", "aonode", "aorun", "aoseq"],
                "data": "the exit context: the activity's parameters and the run fields (outcome, code, policy, command, card, run-id, account)",
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decl(y: &str) -> EventType {
        serde_yaml::from_str(y).unwrap()
    }

    const OK: &str = "type: ao.wfen.run.failed\ndescription: d\nsource: /ao/{estate}/{host}/wfen/daemon\nsubject: the run\nextensions: [aoestate, aorun]\ndata: {type: object, required: [outcome]}\nexample: {specversion: '1.0', id: '1', source: /ao/p/h/wfen/daemon, type: ao.wfen.run.failed, aorun: r1, data: {outcome: failed}}\n";

    #[test]
    fn a_declaration_is_checked() {
        assert!(check_type_decl("wfen", &decl(OK), "f").is_empty());
        for (y, why) in [
            (OK.replace("type: ao.wfen.run.failed\n", "type: wfen.run.failed\n"), "ao.<family>"),
            (OK.replace("type: ao.wfen.run.failed\ndesc", "type: ao.pkmg.run.failed\ndesc"), "its own types"),
            (OK.replace("aorun: r1", "aorun: r1, aobogus: x"), "not declared"),
            (OK.replace("{outcome: failed}", "{}"), "lacks `outcome`"),
            (OK.replace("type: ao.wfen.run.failed, aorun", "type: ao.wfen.run.ended, aorun"), "not this type"),
            (OK.replace("[aoestate, aorun]", "[aoestate, aorun, Bad_X]"), "lower-case"),
            (OK.replace("ao.wfen.run.failed\ndesc", "ao.{family}.run\ndesc"), "families: all"),
        ] {
            let f = check_type_decl("wfen", &decl(&y), "f");
            assert!(f.iter().any(|x| x.message.contains(why)), "{why}: {f:?}");
        }
        assert!(type_matches("ao.{family}.message", "ao.pkmg.message"));
        assert!(!type_matches("ao.{family}.message", "ao.pkmg.x.message"));
    }

    /// THE GATE (with `aoex prvd catalogue --events --check`): the committed
    /// catalogue is what the checkout's declarations make, every declaration
    /// passes, and no declared type is an exit point.
    #[test]
    fn the_committed_catalogue_is_current() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let root = repo.join("..");
        if !root.join("ao-wfen/specs/events").is_dir() {
            eprintln!("SKIP: no sibling ao-wfen checkout with specs/events");
            return;
        }
        let mut cat = fleet(&root);
        cat.check_exits(&crate::exits::fleet(&root));
        let errors: Vec<String> = cat.findings.iter().filter(|f| f.level == crate::Level::Error).map(|f| f.to_string()).collect();
        assert!(errors.is_empty(), "{errors:#?}");
        assert!(cat.types.contains_key("ao.wfen.run.failed"));
        let committed = std::fs::read_to_string(repo.join("specs/catalogs/events.yaml")).unwrap_or_default();
        let made = format!("{}{}", HEAD, serde_yaml::to_string(&cat.to_value(Some(&root))).unwrap());
        assert!(committed == made, "specs/catalogs/events.yaml is stale — regenerate it: aoex prvd catalogue --events --fleet <dir> --out specs/catalogs/events.yaml");
    }
}

/// The generated file's head.
pub const HEAD: &str = "\
# THE FLEET'S EVENT-TYPE CATALOGUE — GENERATED by `aoex prvd catalogue
# --events --fleet <dir> --out specs/catalogs/events.yaml` from every
# family's specs/events/*.yaml (the CloudEvents types it publishes: type,
# source, subject, extensions, a JSON schema of data, an example) and the
# rule that every exit point of specs/catalogs/exits.yaml is the type
# ao.<point id> (D20). Never edit it: regenerate it; `--check` fails when it
# is stale. ao-wfen/docs/md/scheduling-design.md §3.5.
";
