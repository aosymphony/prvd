//! THE UNIFORM LIST PATH AND THE OPERATION `probe` (provider-concept §2.6,
//! §2.1a) — two calls every external contribution may answer, so a host
//! needs no code per provider for them:
//!
//! * `list` — the verb: `{verb: list, point, kind}` → the objects of that
//!   kind the provider sees in its system. The kinds are [`KINDS`]: `jobs`,
//!   `snapshots`, `instances`. The answer is a `result` whose `data` is
//!   `{kind, items: [ … ]}`; an item is an object — by convention with an
//!   `id`, and `name` and `state` where the system has them.
//! * `probe` — an OPERATION of `invoke` ([`PROBE_OPERATION`]): `{verb:
//!   invoke, point, operation: probe}` → is the system reachable from here
//!   with the connection named? Never a write. The answer is `ok` (its
//!   `data.detail` says what answered) or `failed` with `PRVD0005E`.
//!
//! A provider that does not offer one of them answers `refused` with the
//! exit code 3 and `PRVD0004E` ([`not_offered`]) — the host reads that as
//! "not offered", never as a failure.

use std::time::Duration;

use serde_json::{json, Value};

use crate::{call, exit, CallError, CallOutput, ConnRef, ErrorInfo, Event, Outcome, Request, Verb};

/// The kinds of object the uniform list path knows.
pub const KINDS: &[&str] = &["jobs", "snapshots", "instances"];

/// The operation of `invoke` that asks "is the system reachable".
pub const PROBE_OPERATION: &str = "probe";

/// What a provider answered to `list` or to the operation `probe`.
#[derive(Debug, Clone, PartialEq)]
pub enum Answer<T> {
    /// it answered
    Ok(T),
    /// the provider does not offer it (refused, exit 3)
    NotOffered(String),
    /// it tried and failed (the system not reachable, the credentials
    /// refused, a timeout), or its answer is not the protocol's
    Failed(String),
}

/// The request of `list`: the point's objects of one kind. A kind outside
/// [`KINDS`] is refused before anything is called.
pub fn list_request(point: &str, kind: &str, connection: Option<ConnRef>) -> Result<Request, String> {
    if !KINDS.contains(&kind) {
        return Err(format!("`{kind}` is not a kind the list path knows — one of {}", KINDS.join(" · ")));
    }
    let mut r = Request::new(Verb::List);
    r.point = Some(point.to_string());
    r.kind = Some(kind.to_string());
    r.connection = connection;
    Ok(r)
}

/// The request of the operation `probe` at a point.
pub fn probe_request(point: &str, connection: Option<ConnRef>) -> Request {
    let mut r = Request::new(Verb::Invoke);
    r.point = Some(point.to_string());
    r.operation = Some(PROBE_OPERATION.to_string());
    r.connection = connection;
    r
}

fn error_text(o: &CallOutput) -> String {
    let said = match &o.result {
        Event::Result { error: Some(e), .. } => format!("{} {}", e.id, e.message),
        _ => String::new(),
    };
    let err = o.stderr.trim();
    match (said.is_empty(), err.is_empty()) {
        (false, _) => said,
        (true, false) => err.lines().last().unwrap_or("").to_string(),
        (true, true) => format!("it ended {} (exit {}) without saying why", outcome_word(o.outcome), o.exit),
    }
}

fn outcome_word(o: Outcome) -> &'static str {
    match o {
        Outcome::Ok => "ok",
        Outcome::Warn => "warn",
        Outcome::Failed => "failed",
        Outcome::Cancelled => "cancelled",
        Outcome::Timeout => "timeout",
        Outcome::Refused => "refused",
    }
}

fn unsupported(o: &CallOutput) -> bool {
    let said = matches!(&o.result, Event::Result { outcome: Outcome::Refused, exit: exit::UNSUPPORTED, .. });
    said || (o.outcome == Outcome::Refused && o.exit == exit::UNSUPPORTED)
}

/// The items of a `list` result: `data.items` (an array), or `data` itself
/// when it is an array.
pub fn items_of(result: &Event) -> Result<Vec<Value>, String> {
    let Event::Result { data, .. } = result else {
        return Err("not a result".into());
    };
    match data {
        Some(Value::Array(a)) => Ok(a.clone()),
        Some(Value::Object(m)) => match m.get("items") {
            Some(Value::Array(a)) => Ok(a.clone()),
            _ => Err("the result's data has no `items` array".into()),
        },
        _ => Err("the result carries no data (a list answers `data: {items: [ … ]}`)".into()),
    }
}

/// THE HOST'S `list`: call `program args…` once and read its items.
pub fn list(program: &str, args: &[String], point: &str, kind: &str, connection: Option<ConnRef>, deadline: Option<Duration>, grace: Duration) -> Result<Answer<Vec<Value>>, CallError> {
    let req = list_request(point, kind, connection).map_err(CallError::Request)?;
    let o = call(program, args, &req, deadline, grace, |_| {})?;
    if unsupported(&o) {
        return Ok(Answer::NotOffered(error_text(&o)));
    }
    if !matches!(o.outcome, Outcome::Ok | Outcome::Warn) {
        return Ok(Answer::Failed(error_text(&o)));
    }
    if o.missing_result {
        return Ok(Answer::Failed("it exited 0 without a result — a list ends with `result` and its items".into()));
    }
    Ok(match items_of(&o.result) {
        Ok(items) => Answer::Ok(items),
        Err(e) => Answer::Failed(e),
    })
}

/// THE HOST'S `probe` OPERATION: call `program args…` once; `Ok` carries
/// what the provider said answered (`data.detail`, may be empty).
pub fn probe(program: &str, args: &[String], point: &str, connection: Option<ConnRef>, deadline: Option<Duration>, grace: Duration) -> Result<Answer<String>, CallError> {
    let o = call(program, args, &probe_request(point, connection), deadline, grace, |_| {})?;
    if unsupported(&o) {
        return Ok(Answer::NotOffered(error_text(&o)));
    }
    if !matches!(o.outcome, Outcome::Ok | Outcome::Warn) {
        return Ok(Answer::Failed(error_text(&o)));
    }
    let detail = match &o.result {
        Event::Result { data: Some(d), .. } => d.get("detail").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        _ => String::new(),
    };
    Ok(Answer::Ok(detail))
}

// ── the provider's side ─────────────────────────────────────────────────

/// A `list` result: the items of a kind.
pub fn items(kind: &str, items: Vec<Value>) -> Event {
    let mut e = Event::result(Outcome::Ok);
    if let Event::Result { data, .. } = &mut e {
        *data = Some(json!({ "kind": kind, "items": items }));
    }
    e
}

/// "This provider does not offer it" — `list` of a kind it has none of, the
/// operation `probe`: refused, exit 3, `PRVD0004E`.
pub fn not_offered(what: &str) -> Event {
    Event::Result {
        outcome: Outcome::Refused,
        exit: exit::UNSUPPORTED,
        handle: None,
        outputs: Default::default(),
        error: Some(ErrorInfo { id: "PRVD0004E".into(), message: format!("the provider does not offer {what}") }),
        data: None,
    }
}

/// The operation `probe` answered: the system is reachable.
pub fn reachable(detail: &str) -> Event {
    let mut e = Event::result(Outcome::Ok);
    if let Event::Result { data, .. } = &mut e {
        *data = Some(json!({ "reachable": true, "detail": detail }));
    }
    e
}

/// The operation `probe` answered: the system is not reachable
/// (`PRVD0005E`).
pub fn unreachable(why: &str) -> Event {
    let mut e = Event::result(Outcome::Failed);
    if let Event::Result { error, data, .. } = &mut e {
        *error = Some(ErrorInfo { id: "PRVD0005E".into(), message: format!("the system is not reachable: {why}") });
        *data = Some(json!({ "reachable": false }));
    }
    e
}

/// THE PROVIDER'S SIDE OF BOTH: what a program answers to a request that is
/// `list` or the operation `probe`, given what it can do — `None` for every
/// other request (the program's own handler goes on). `lister(kind)` gives
/// the items of a kind (`None` = the kind is not offered, `Err` = the
/// system did not answer); `prober` says what answered, or why nothing did
/// (`None` = no probe operation).
pub fn answer(
    req: &Request,
    lister: impl FnOnce(&str) -> Option<Result<Vec<Value>, String>>,
    prober: Option<impl FnOnce() -> Result<String, String>>,
) -> Option<Event> {
    match req.verb {
        Verb::List => {
            let kind = req.kind.as_deref().unwrap_or("");
            if !KINDS.contains(&kind) {
                return Some(not_offered(&format!("a list of `{kind}` (the kinds are {})", KINDS.join(" · "))));
            }
            Some(match lister(kind) {
                Some(Ok(v)) => items(kind, v),
                Some(Err(why)) => {
                    let mut e = Event::result(Outcome::Failed);
                    if let Event::Result { error, .. } = &mut e {
                        *error = Some(ErrorInfo { id: "PRVD0005E".into(), message: format!("the system is not reachable: {why}") });
                    }
                    e
                }
                None => not_offered(&format!("a list of {kind}")),
            })
        }
        Verb::Invoke if req.operation.as_deref() == Some(PROBE_OPERATION) => Some(match prober {
            Some(p) => match p() {
                Ok(detail) => reachable(&detail),
                Err(why) => unreachable(&why),
            },
            None => not_offered("the operation probe"),
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::serve;

    fn served(req: &Request, lister: impl FnOnce(&str) -> Option<Result<Vec<Value>, String>>, prober: Option<fn() -> Result<String, String>>) -> (i32, Event) {
        let body = serde_json::to_string(req).unwrap();
        let mut out = Vec::new();
        let code = serve(body.as_bytes(), &mut out, |r, _| answer(r, lister, prober).unwrap_or_else(|| Event::result(Outcome::Failed)));
        let last = String::from_utf8(out).unwrap().lines().last().unwrap().to_string();
        (code, serde_json::from_str(&last).unwrap())
    }

    // tests: list items
    #[test]
    fn a_list_request_names_point_and_kind_and_only_a_known_kind() {
        let r = list_request("wfen.runner", "jobs", Some(ConnRef { ty: "sap".into(), name: "PRD".into() })).unwrap();
        assert_eq!((r.verb, r.point.as_deref(), r.kind.as_deref()), (Verb::List, Some("wfen.runner"), Some("jobs")));
        assert!(r.validate().is_ok());
        assert!(list_request("wfen.runner", "volumes", None).unwrap_err().contains("jobs · snapshots · instances"));
        let p = probe_request("wfen.runner", None);
        assert_eq!((p.verb, p.operation.as_deref()), (Verb::Invoke, Some("probe")));
        assert!(p.validate().is_ok());
    }

    // tests: list items
    #[test]
    fn the_provider_answers_a_list_with_its_items_or_not_offered() {
        let req = list_request("wfen.runner", "jobs", None).unwrap();
        let (code, res) = served(&req, |k| (k == "jobs").then(|| Ok(vec![json!({"id": "J1", "state": "running"}), json!({"id": "J2"})])), None);
        assert_eq!(code, 0);
        let got = items_of(&res).unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(got[0]["id"], "J1");
        let req = list_request("wfen.runner", "snapshots", None).unwrap();
        let (code, res) = served(&req, |k| (k == "jobs").then(|| Ok(vec![])), None);
        assert_eq!(code, exit::UNSUPPORTED, "not offered is exit 3");
        assert!(matches!(&res, Event::Result { outcome: Outcome::Refused, error: Some(e), .. } if e.id == "PRVD0004E" && e.message.contains("a list of snapshots")), "{res:?}");
        let (code, res) = served(&list_request("wfen.runner", "jobs", None).unwrap(), |_| Some(Err("connection refused".into())), None);
        assert_eq!(code, exit::FAILED);
        assert!(matches!(&res, Event::Result { error: Some(e), .. } if e.id == "PRVD0005E"), "{res:?}");
    }

    // tests: probe
    #[test]
    fn the_provider_answers_the_probe_operation_reachable_unreachable_or_not_offered() {
        let req = probe_request("wfen.runner", None);
        let (code, res) = served(&req, |_| None, Some(|| Ok("the scheduler answers (version 9)".to_string())));
        assert_eq!(code, 0);
        assert!(matches!(&res, Event::Result { data: Some(d), .. } if d["reachable"] == true && d["detail"] == "the scheduler answers (version 9)"), "{res:?}");
        let (code, res) = served(&req, |_| None, Some(|| Err("no route to host".to_string())));
        assert_eq!(code, exit::FAILED);
        assert!(matches!(&res, Event::Result { error: Some(e), .. } if e.id == "PRVD0005E" && e.message.contains("no route to host")), "{res:?}");
        let (code, _) = served(&req, |_| None, None);
        assert_eq!(code, exit::UNSUPPORTED);
        // every other request is the program's own
        let mut other = Request::new(Verb::Describe);
        other.point = None;
        assert!(answer(&other, |_| None, None::<fn() -> Result<String, String>>).is_none());
    }

    // tests: list items
    #[test]
    fn items_are_read_from_data_items_or_a_bare_array() {
        assert_eq!(items_of(&items("jobs", vec![json!({"id": 1})])).unwrap().len(), 1);
        let mut bare = Event::result(Outcome::Ok);
        if let Event::Result { data, .. } = &mut bare {
            *data = Some(json!([{"id": "a"}, {"id": "b"}]));
        }
        assert_eq!(items_of(&bare).unwrap().len(), 2);
        assert!(items_of(&Event::result(Outcome::Ok)).unwrap_err().contains("no data"));
    }

    /// A stand-in provider program (a shell script speaking the protocol)
    /// called through [`list`] and [`probe`]: the host's side end to end.
    #[cfg(unix)]
    fn stand_in(dir: &std::path::Path, body: &str) -> String {
        use std::os::unix::fs::PermissionsExt;
        let p = dir.join("provider.sh");
        std::fs::write(&p, format!("#!/bin/sh\nreq=$(cat)\n{body}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p.display().to_string()
    }

    // tests: list items, probe
    #[cfg(unix)]
    #[test]
    fn the_host_lists_and_probes_a_stand_in_program() {
        let d = tempfile::tempdir().unwrap();
        let prog = stand_in(
            d.path(),
            r#"case "$req" in
  *'"verb":"list"'*'"kind":"jobs"'*) echo '{"event":"log","stream":"out","line":"asking the scheduler"}'; echo '{"event":"result","outcome":"ok","exit":0,"data":{"kind":"jobs","items":[{"id":"J1","name":"nightly","state":"running"}]}}'; exit 0 ;;
  *'"verb":"list"'*) echo '{"event":"result","outcome":"refused","exit":3,"error":{"id":"PRVD0004E","message":"the provider does not offer a list of that kind"}}'; exit 3 ;;
  *'"operation":"probe"'*) echo '{"event":"result","outcome":"failed","exit":1,"error":{"id":"PRVD0005E","message":"the system is not reachable: connection refused"}}'; exit 1 ;;
esac"#,
        );
        let g = Duration::from_secs(2);
        let t = Some(Duration::from_secs(20));
        match list(&prog, &[], "wfen.runner", "jobs", None, t, g).unwrap() {
            Answer::Ok(items) => assert_eq!(items[0]["name"], "nightly"),
            other => panic!("{other:?}"),
        }
        assert!(matches!(list(&prog, &[], "wfen.runner", "snapshots", None, t, g).unwrap(), Answer::NotOffered(m) if m.contains("PRVD0004E")));
        assert!(matches!(probe(&prog, &[], "wfen.runner", None, t, g).unwrap(), Answer::Failed(m) if m.contains("connection refused")));
        assert!(matches!(list(&prog, &[], "wfen.runner", "volumes", None, t, g), Err(CallError::Request(_))), "an unknown kind is never sent");
        assert!(matches!(list("/no/such/provider-program", &[], "wfen.runner", "jobs", None, t, g), Err(CallError::Spawn(_))));
    }
}
