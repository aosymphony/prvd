//! WHAT `aoex prvd` ASKS AN EXTERNAL CONTRIBUTION'S PROGRAM through the
//! provider protocol (prvd-protocol `list`):
//!
//! * THE OPERATION `probe` (provider-concept §2.1a): `aoex prvd probe` calls
//!   it at every external contribution of a part — is the system reachable
//!   from here? A built-in contribution has no such operation: it reports
//!   "probe operation: not offered".
//! * THE UNIFORM LIST PATH (§2.6 `list`): `aoex prvd list items --provider P
//!   --kind jobs|snapshots|instances` asks every external contribution of
//!   the provider for its objects of that kind.
//!
//! Before a program is started the settings of external providers are read
//! (prvd-protocol `policy`): `prvd.external.allow` may refuse it by name
//! (PRVD3130E), `prvd.external.cancel-grace-secs` is the grace of a call
//! that runs past its deadline. A request carries a connection only by
//! reference (`<type>/<name>`), never a secret.

use super::*;
use prvd_manifest::{Contribution, Load};
use prvd_protocol::list::{self as wire, Answer};
use prvd_protocol::{policy, ConnRef};
use std::time::Duration;

/// The seconds one call of `probe` may take.
const PROBE_DEADLINE_SECS: u64 = 60;

/// An external contribution that speaks the protocol (not `protocol: line`,
/// which has neither a list nor operations beyond its markers).
pub(crate) fn speaks_protocol(c: &Contribution) -> bool {
    c.load == Load::External && c.exec.is_some() && c.protocol.as_ref().and_then(|p| p.as_str()) != Some("line")
}

/// The program of an external contribution: an absolute path as written; a
/// file of the part's root (`bin/<program>` of a drop-in); else a bare name
/// is a program on PATH (`aoex-sapi`).
pub(crate) fn program_of(l: &Located, c: &Contribution) -> Option<(String, Vec<String>)> {
    let e = c.exec.as_ref()?;
    let p = Path::new(&e.program);
    let prog = if p.is_absolute() {
        e.program.clone()
    } else {
        let here = l.root().join(p);
        if here.is_file() || e.program.contains('/') {
            here.display().to_string()
        } else {
            e.program.clone()
        }
    };
    Some((prog, e.args.clone()))
}

fn certified(l: &Located) -> bool {
    l.part.certification.iter().any(|c| c.status == "certified")
}

/// `prvd.external.allow` and the family's decision, with the checksums of
/// its programs (`prvd.external.changed`): may this part's programs run here?
pub(crate) fn admitted(l: &Located) -> Result<(), String> {
    policy::admit_external(&l.part.provider, certified(l)).map_err(|m| format!("PRVD3130E {m}"))?;
    use prvd_lifecycle as lc;
    match lc::admit_checked(&lc::data_dir(), &l.family, &l.part.provider, lc::now())? {
        // a probe or a list of a suspended provider starts nothing at it
        Err(r) if r.state == "changed" => Err(format!("{} {r}", r.id())),
        _ => Ok(()),
    }
}

/// `<type>/<name>` of a flag.
pub(crate) fn conn_ref(which: &str) -> Result<ConnRef, Fail> {
    match which.split_once('/') {
        Some((t, n)) if prvd_conn::valid_name(t) && prvd_conn::valid_name(n) => Ok(ConnRef { ty: t.to_string(), name: n.to_string() }),
        _ => Err(usage(format!("`{which}` is not <type>/<name> (sap/PRD)"))),
    }
}

/// The connection a call names when none is given: of the part's first
/// connection type that has one — the name the fleet rule selects
/// (`AO_CONNECTION_<TYPE>`, else `default`) when it exists, else the first.
pub(crate) fn connection_of(cli: &Cli, l: &Located) -> Option<ConnRef> {
    let (r, all) = (resolver(cli).ok()?, types(cli).ok()?);
    for t in &l.part.connections {
        let Some(ty) = all.get(t) else { continue };
        let found = r.list(&[ty]);
        let want = prvd_conn::select_name(None, None, t);
        let name = found.iter().find(|(_, n, _, _)| *n == want).or(found.first()).map(|(_, n, _, _)| n.clone());
        if let Some(name) = name {
            return Some(ConnRef { ty: t.clone(), name });
        }
    }
    None
}

/// THE OPERATION `probe` of every contribution of a part: one entry per
/// contribution (`probe`: ok · not offered · failed · refused) and the
/// findings that fail the part's probe.
pub(crate) fn probe_operations(cli: &Cli, l: &Located) -> (Vec<Value>, Vec<String>) {
    let mut ops = Vec::new();
    let mut findings = Vec::new();
    let external: Vec<&Contribution> = l.part.contributes.iter().filter(|c| speaks_protocol(c)).collect();
    let allowed = if external.is_empty() { Ok(()) } else { admitted(l) };
    let grace = policy::cancel_grace();
    let conn = if external.is_empty() { None } else { connection_of(cli, l) };
    for c in &l.part.contributes {
        let mut entry = json!({ "point": c.point, "name": c.name, "load": c.load.as_str() });
        let mut set = |state: &str, detail: String| {
            entry["probe"] = json!(state);
            if !detail.is_empty() {
                entry["detail"] = json!(detail);
            }
        };
        if !speaks_protocol(c) {
            set("not offered", if c.load == Load::Builtin { "built into its family's program".to_string() } else { "a line-mode program has no operations".to_string() });
            ops.push(entry);
            continue;
        }
        let at = format!("{} {}", c.point, c.name);
        match (&allowed, &grace, program_of(l, c)) {
            (Err(m), _, _) => {
                set("refused", m.clone());
                findings.push(format!("{at}: {m}"));
            }
            (_, Err(m), _) => {
                set("failed", m.clone());
                findings.push(format!("{at}: {m}"));
            }
            (_, _, None) => set("not offered", "no program is declared".to_string()),
            (Ok(()), Ok(grace), Some((prog, args))) => match wire::probe(&prog, &args, &c.point, conn.clone(), Some(Duration::from_secs(PROBE_DEADLINE_SECS)), *grace) {
                Ok(Answer::Ok(detail)) => set("ok", detail),
                Ok(Answer::NotOffered(_)) => set("not offered", "the program has no operation probe".to_string()),
                Ok(Answer::Failed(m)) => {
                    findings.push(format!("{at}: probe operation: {m}"));
                    set("failed", m);
                }
                Err(e) => {
                    findings.push(format!("{at}: probe operation: {e}"));
                    set("failed", e.to_string());
                }
            },
        }
        ops.push(entry);
    }
    (ops, findings)
}

/// The lines `probe` prints below a part's row: one per external
/// contribution, and one for its built-in ones.
pub(crate) fn probe_lines(ops: &[Value]) -> Vec<String> {
    let mut out = Vec::new();
    let mut builtin = 0;
    for o in ops {
        if o["load"] == "builtin" {
            builtin += 1;
            continue;
        }
        let detail = o["detail"].as_str().map(|d| format!(" — {d}")).unwrap_or_default();
        out.push(format!("{} {}: probe operation: {}{detail}", o["point"].as_str().unwrap_or(""), o["name"].as_str().unwrap_or(""), o["probe"].as_str().unwrap_or("")));
    }
    if builtin > 0 {
        out.push(format!("{builtin} built-in contribution(s): probe operation: not offered"));
    }
    out
}

// ── list items ──────────────────────────────────────────────────────────

/// `--kind`: the kinds of object the uniform list path knows.
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Kind {
    Jobs,
    Snapshots,
    Instances,
}

impl Kind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Kind::Jobs => "jobs",
            Kind::Snapshots => "snapshots",
            Kind::Instances => "instances",
        }
    }
}

pub(crate) struct ListArgs<'a> {
    pub provider: &'a str,
    pub kind: Kind,
    pub point: Option<&'a str>,
    pub connection: Option<&'a str>,
    pub timeout: u64,
}

fn word(item: &Value, keys: &[&str]) -> String {
    keys.iter()
        .find_map(|k| match &item[*k] {
            Value::String(s) => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        })
        .unwrap_or_default()
}

/// `list items --provider P [--family F] --kind K [--point POINT]
/// [--connection T/N]`: the provider's objects of a kind, asked of every
/// external contribution through the protocol's `list`.
pub(crate) fn list_items(cli: &Cli, a: &ListArgs, json: bool) -> Result<(), Fail> {
    let (cat, _) = load(cli)?;
    let parts: Vec<&Located> = match cli.family.as_deref() {
        Some(f) => vec![crate::life::part_of(&cat, f, a.provider)?],
        None => cat.parts.iter().filter(|l| l.part.provider == a.provider).collect(),
    };
    if parts.is_empty() {
        return Err(not_found(format!("no provider `{}` — `aoex prvd list` shows them", a.provider)));
    }
    let kind = a.kind.as_str();
    let given = a.connection.filter(|c| !c.trim().is_empty()).map(conn_ref).transpose()?;
    let grace = policy::cancel_grace().map_err(usage)?;
    let (mut items, mut skipped, mut not_offered, mut failed) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut asked = 0;
    for l in parts {
        let conn = given.clone().or_else(|| connection_of(cli, l));
        for c in l.part.contributes.iter().filter(|c| point_matches(a.point, &c.point)) {
            let who = json!({ "family": l.family, "point": c.point, "contribution": c.name });
            if !speaks_protocol(c) {
                let mut s = who.clone();
                s["why"] = json!(if c.load == Load::Builtin {
                    format!("built into family {}'s program — its own command lists them (aoex {} list {kind})", l.family, c.point.split('.').next().unwrap_or(&l.family))
                } else {
                    "a line-mode program has no list".to_string()
                });
                skipped.push(s);
                continue;
            }
            admitted(l).map_err(|m| Fail { code: 4, error: "refused", message: m })?;
            let Some((prog, args)) = program_of(l, c) else { continue };
            asked += 1;
            match wire::list(&prog, &args, &c.point, kind, conn.clone(), Some(Duration::from_secs(a.timeout.max(1))), grace) {
                Ok(Answer::Ok(found)) => {
                    for item in found {
                        let mut row = who.clone();
                        row["id"] = json!(word(&item, &["id", "name"]));
                        row["name"] = json!(word(&item, &["name", "title"]));
                        row["state"] = json!(word(&item, &["state", "status", "phase"]));
                        row["item"] = item;
                        items.push(row);
                    }
                }
                Ok(Answer::NotOffered(_)) => not_offered.push(who),
                Ok(Answer::Failed(m)) => {
                    let mut f = who;
                    f["error"] = json!(m);
                    failed.push(f);
                }
                Err(e) => {
                    let mut f = who;
                    f["error"] = json!(e.to_string());
                    failed.push(f);
                }
            }
        }
    }
    if asked == 0 {
        return Err(not_found(format!(
            "provider `{}` has no external contribution{} — the uniform list path is the provider protocol's; a built-in contribution's {kind} are listed by its family's own command",
            a.provider,
            a.point.map(|p| format!(" at {p}")).unwrap_or_default()
        )));
    }
    if json {
        emit(&json!({ "provider": a.provider, "kind": kind, "items": items, "not_offered": not_offered, "failed": failed, "skipped": skipped }))?;
    } else {
        print!("{}", table(&["family", "point", "contribution", "id", "name", "state"], &items));
        println!("{} {kind}", items.len());
        for n in &not_offered {
            println!("  {} {}: a list of {kind} is not offered", n["point"].as_str().unwrap_or(""), n["contribution"].as_str().unwrap_or(""));
        }
        for f in &failed {
            println!("  {} {}: FAILED — {}", f["point"].as_str().unwrap_or(""), f["contribution"].as_str().unwrap_or(""), f["error"].as_str().unwrap_or(""));
        }
    }
    if !failed.is_empty() {
        return Err(Fail { code: 1, error: "list-failed", message: format!("{} contribution(s) did not answer the list of {kind}", failed.len()) });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn located(text: &str, path: &str, source: prvd_manifest::Source) -> Located {
        Located { family: "wfen".into(), path: PathBuf::from(path), source, part: prvd_manifest::Part::parse(text, "t").unwrap() }
    }

    const PART: &str = "provider: acme\nversion: 0.1.0\nstate: partial\nlicence: Proprietary\nrequires: {protocol: [1]}\ncontributes:\n  - {point: wfen.runner, name: acme, load: external, exec: {program: bin/acme, args: [prvd]}, protocol: 1}\n  - {point: wfen.runner, name: acme-line, load: external, exec: {program: acme-line}, protocol: line}\n  - {point: wfen.trigger, name: acme-builtin, load: builtin, crate: wfen-lib-acme}\n";

    // tests: probe, list items
    #[test]
    fn only_an_external_program_speaking_the_protocol_is_called() {
        let l = located(PART, "/appl/ao/wfen/providers/acme/provider.yaml", prvd_manifest::Source::Local);
        let speaks: Vec<bool> = l.part.contributes.iter().map(speaks_protocol).collect();
        assert_eq!(speaks, vec![true, false, false]);
        // a drop-in's program is a file of its own directory, with its leading arguments
        assert_eq!(program_of(&l, &l.part.contributes[0]), Some(("/appl/ao/wfen/providers/acme/bin/acme".to_string(), vec!["prvd".to_string()])));
        // a bare name that is no file of the part's root is a program on PATH
        assert_eq!(program_of(&l, &l.part.contributes[1]).unwrap().0, "acme-line");
        assert_eq!(program_of(&l, &l.part.contributes[2]), None);
    }

    // tests: probe
    #[test]
    fn the_probe_lines_name_each_external_contribution_and_count_the_built_in_ones() {
        let ops = vec![
            json!({ "point": "wfen.runner", "name": "acme", "load": "external", "probe": "ok", "detail": "the scheduler answers" }),
            json!({ "point": "wfen.runner", "name": "acme-line", "load": "external", "probe": "not offered", "detail": "a line-mode program has no operations" }),
            json!({ "point": "wfen.trigger", "name": "acme-builtin", "load": "builtin", "probe": "not offered" }),
        ];
        assert_eq!(
            probe_lines(&ops),
            vec![
                "wfen.runner acme: probe operation: ok — the scheduler answers".to_string(),
                "wfen.runner acme-line: probe operation: not offered — a line-mode program has no operations".to_string(),
                "1 built-in contribution(s): probe operation: not offered".to_string(),
            ]
        );
    }

    // tests: list items
    #[test]
    fn a_connection_is_named_by_reference_and_an_items_words_are_read() {
        assert_eq!(conn_ref("sap/PRD").unwrap(), ConnRef { ty: "sap".into(), name: "PRD".into() });
        assert_eq!(conn_ref("sap").unwrap_err().code, 2);
        assert_eq!(conn_ref("sap/../x").unwrap_err().code, 2);
        let item = json!({ "id": 42, "title": "nightly", "status": "running" });
        assert_eq!((word(&item, &["id", "name"]), word(&item, &["name", "title"]), word(&item, &["state", "status", "phase"])), ("42".to_string(), "nightly".to_string(), "running".to_string()));
        assert_eq!(Kind::Snapshots.as_str(), "snapshots");
        assert!(prvd_protocol::list::KINDS.contains(&Kind::Jobs.as_str()) && prvd_protocol::list::KINDS.contains(&Kind::Instances.as_str()));
    }
}
