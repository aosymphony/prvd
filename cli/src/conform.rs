//! `test provider` — THE CONFORMANCE KIT: a provider program is called with
//! the verbs of the provider protocol and judged by what it answers — the
//! same calls a host makes (prvd_protocol::call), with a deadline. Every
//! case says what the protocol requires and what the program did:
//!
//! * `describe` — ok, `data.protocol` names a version the host speaks,
//!   `data.provider` is the provider's id;
//! * `bad-request` — a request that is not the protocol's (protocol 999) is
//!   refused: exit 2, a `result` with outcome refused;
//! * `unknown-handle` — `status` with a handle no call made: an answer with
//!   a `result` (exit 3 unsupported, 1 failed or 2 refused), never a crash
//!   without one;
//! * `check` (with `--connection`) — a `result`, ok when the stand-in or the
//!   system answers;
//! * `invoke` (with `--operation`, against a stand-in the author names by
//!   `--connection`) — ok; its events framed;
//! * `framing` — every line of every answer is an event of the protocol.
//!
//! The program: the provider's external contribution (`exec.program`,
//! relative to its part's root), or `--program`. The result is kept as
//! `$AO_DATA/state/prvd/conformance/<provider>.json` and, when every case
//! passes, it gives the CERTIFICATION ENTRY for the part (`status: in-test`
//! — `certified` is the certifier's word after a recorded real run).

use super::*;
use prvd_manifest::Finding;
use prvd_protocol::{call, ConnRef, Event, Outcome, Request, Verb, PROTOCOL};
use std::time::Duration;

pub(crate) struct Args<'a> {
    pub provider: &'a str,
    pub program: Option<&'a Path>,
    pub connection: Option<&'a str>,
    pub operation: Option<&'a str>,
    pub point: Option<&'a str>,
    pub timeout: u64,
}

/// One case of the kit.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct Case {
    pub case: String,
    pub pass: bool,
    /// skipped: not asked for (no --connection, no --operation)
    pub skipped: bool,
    pub said: String,
}

fn conn(s: &str) -> Result<ConnRef, Fail> {
    let (t, n) = s.split_once('/').filter(|(t, n)| !t.is_empty() && !n.is_empty()).ok_or_else(|| usage(format!("--connection {s}: <type>/<name> (sap/PRD)")))?;
    Ok(ConnRef { ty: t.into(), name: n.into() })
}

fn result_of(ev: &Event) -> (Outcome, i32, Option<serde_json::Value>) {
    match ev {
        Event::Result { outcome, exit, data, .. } => (*outcome, *exit, data.clone()),
        _ => (Outcome::Failed, 1, None),
    }
}

/// Runs the kit against `program` (the provider `provider`).
pub(crate) fn run_kit(program: &str, a: &Args, point: &str) -> Result<Vec<Case>, Fail> {
    let dl = Some(Duration::from_secs(a.timeout.max(1)));
    let grace = Duration::from_secs(2);
    let mut cases = Vec::new();
    let mut framing_ok = true;
    let one = |name: &str, req: &Request, judge: &dyn Fn(&prvd_protocol::CallOutput) -> Result<String, String>| -> (Case, bool) {
        let (pass, said, framed) = match call(program, &[], req, dl, grace, |_| {}) {
            Ok(o) => match judge(&o) {
                Ok(s) => (true, s, true),
                Err(s) => (false, s, true),
            },
            Err(prvd_protocol::CallError::Framing(f)) => (false, format!("the answer is not framed: {f}"), false),
            Err(e) => (false, e.to_string(), true),
        };
        (Case { case: name.into(), pass, skipped: false, said }, framed)
    };
    let mut push = |cases: &mut Vec<Case>, (c, framed): (Case, bool)| {
        framing_ok &= framed;
        cases.push(c);
    };
    // describe
    let id = a.provider.to_string();
    let c = one("describe", &Request::new(Verb::Describe), &|o| {
        let (out, _, data) = result_of(&o.result);
        if o.missing_result || out != Outcome::Ok {
            return Err(format!("outcome {out:?}{}", if o.missing_result { ", no result event" } else { "" }));
        }
        let d = data.ok_or("no data: describe answers the manifest and the protocol versions")?;
        let speaks: Vec<u32> = d["protocol"].as_array().map(|v| v.iter().filter_map(|x| x.as_u64()).map(|x| x as u32).collect()).unwrap_or_default();
        if prvd_protocol::negotiate(PROTOCOL, &speaks).is_none() {
            return Err(format!("data.protocol {speaks:?}: none the host speaks ({PROTOCOL:?})"));
        }
        if d["provider"].as_str() != Some(id.as_str()) {
            return Err(format!("data.provider {}: not {id}", d["provider"]));
        }
        Ok(format!("ok — protocol {speaks:?}, provider {id}"))
    });
    push(&mut cases, c);
    // a request that is not the protocol's: written by hand, the host's own call refuses to send one
    {
        let started = std::time::Instant::now();
        let out = std::process::Command::new(program)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
            .and_then(|mut c| {
                use std::io::Write;
                let _ = c.stdin.take().map(|mut s| s.write_all(br#"{"protocol":999,"verb":"describe"}"#));
                // the time the other cases have
                let (tx, rx) = std::sync::mpsc::channel();
                let mut so = c.stdout.take();
                std::thread::spawn(move || {
                    let mut b = Vec::new();
                    let r = so.as_mut().map_or(Ok(0), |s| std::io::Read::read_to_end(s, &mut b));
                    let _ = tx.send(r.map(|_| b));
                });
                let within = Duration::from_secs(a.timeout.max(1));
                let end = started + within;
                loop {
                    if let Some(status) = c.try_wait()? {
                        // a child of the program may hold its output open
                        let stdout = rx.recv_timeout(Duration::from_secs(2)).unwrap_or(Ok(Vec::new()))?;
                        return Ok(std::process::Output { status, stdout, stderr: Vec::new() });
                    }
                    if std::time::Instant::now() >= end {
                        c.kill()?;
                        c.wait()?;
                        return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, format!("no answer to a bad request within {} s", within.as_secs())));
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
            });
        let (pass, said) = match out {
            Ok(o) => {
                let last = String::from_utf8_lossy(&o.stdout).lines().rfind(|l| !l.trim().is_empty()).map(String::from).unwrap_or_default();
                let ev: Option<Event> = serde_json::from_str(&last).ok();
                let code = o.status.code().unwrap_or(-1);
                match ev.as_ref().map(result_of) {
                    Some((Outcome::Refused, 2, _)) if code == 2 => (true, "refused, exit 2".to_string()),
                    Some((oc, ex, _)) => (false, format!("outcome {oc:?}, exit {ex} (process {code}): a request of protocol 999 is refused with exit 2")),
                    None => (false, format!("no result event (exit {code})")),
                }
            }
            Err(e) => (false, format!("{program}: {e}")),
        };
        cases.push(Case { case: "bad-request".into(), pass, skipped: false, said });
    }
    // a handle no call made
    let mut st = Request::new(Verb::Status);
    st.handle = Some("ao-conformance-no-such-handle".into());
    let c = one("unknown-handle", &st, &|o| {
        let (out, ex, _) = result_of(&o.result);
        if o.missing_result {
            return Err(format!("no result event (exit {})", o.exit));
        }
        if ex == 0 {
            return Err("ok for a handle no call made".into());
        }
        Ok(format!("{out:?}, exit {ex}"))
    });
    push(&mut cases, c);
    // check
    match a.connection {
        Some(c) => {
            let mut r = Request::new(Verb::Check);
            r.connection = Some(conn(c)?);
            let c = one("check", &r, &|o| {
                let (out, ex, _) = result_of(&o.result);
                if o.missing_result || !matches!(out, Outcome::Ok | Outcome::Warn) {
                    return Err(format!("outcome {out:?}, exit {ex}"));
                }
                Ok(format!("{out:?}"))
            });
            push(&mut cases, c);
        }
        None => cases.push(Case { case: "check".into(), pass: true, skipped: true, said: "no --connection".into() }),
    }
    // invoke
    match a.operation {
        Some(op) => {
            let mut r = Request::new(Verb::Invoke);
            r.point = Some(point.to_string());
            r.operation = Some(op.to_string());
            r.connection = a.connection.map(conn).transpose()?;
            let c = one("invoke", &r, &|o| {
                let (out, ex, _) = result_of(&o.result);
                if o.missing_result || !matches!(out, Outcome::Ok | Outcome::Warn) {
                    return Err(format!("outcome {out:?}, exit {ex}"));
                }
                Ok(format!("{out:?}, {} event(s) before the result", o.events.len()))
            });
            push(&mut cases, c);
        }
        None => cases.push(Case { case: "invoke".into(), pass: true, skipped: true, said: "no --operation".into() }),
    }
    drop(push);
    cases.push(Case { case: "framing".into(), pass: framing_ok, skipped: false, said: if framing_ok { "every line an event".into() } else { "a line that is no event".into() } });
    Ok(cases)
}

/// THE DESCRIBE HANDSHAKE of `check --describe true`: every external
/// contribution's program is asked `describe` and its answer held against
/// the part — a protocol both sides speak (`requires.protocol` and the
/// host's), the provider's id, and every point the part contributes to
/// named in `data.points` when the program names points. A program that
/// does not start or does not answer is an error of its part.
pub(crate) fn describe_findings(cat: &Catalogue, provider: Option<&str>, timeout: u64) -> Vec<Finding> {
    let mut out = Vec::new();
    for l in &cat.parts {
        if provider.is_some_and(|p| l.part.provider != p) {
            continue;
        }
        let at = l.path.display().to_string();
        let progs: std::collections::BTreeSet<String> = l.part.contributes.iter().filter(|c| c.load == prvd_manifest::Load::External).filter(|c| c.protocol.as_ref().and_then(|p| p.as_str()) != Some("line")).filter_map(|c| c.exec.as_ref().map(|e| e.program.clone())).collect();
        for prog in progs {
            let path = if Path::new(&prog).is_absolute() { PathBuf::from(&prog) } else { l.root().join(&prog) };
            let o = match call(&path.display().to_string(), &[], &Request::new(Verb::Describe), Some(Duration::from_secs(timeout.max(1))), Duration::from_secs(2), |_| {}) {
                Ok(o) => o,
                Err(e) => {
                    out.push(Finding::error(&at, format!("describe of {prog}: {e}")));
                    continue;
                }
            };
            let (oc, _, data) = result_of(&o.result);
            let Some(d) = data.filter(|_| oc == Outcome::Ok && !o.missing_result) else {
                out.push(Finding::error(&at, format!("describe of {prog}: outcome {oc:?}, no manifest answered")));
                continue;
            };
            let speaks: Vec<u32> = d["protocol"].as_array().map(|v| v.iter().filter_map(|x| x.as_u64()).map(|x| x as u32).collect()).unwrap_or_default();
            let host: Vec<u32> = PROTOCOL.iter().copied().filter(|v| l.part.requires.protocol.is_empty() || l.part.requires.protocol.contains(v)).collect();
            if prvd_protocol::negotiate(&host, &speaks).is_none() {
                out.push(Finding::error(&at, format!("describe of {prog}: it speaks protocol {speaks:?}, the part and the host {host:?} — none in common")));
            }
            if d["provider"].as_str() != Some(l.part.provider.as_str()) {
                out.push(Finding::error(&at, format!("describe of {prog}: it says provider {}, the part is {}", d["provider"], l.part.provider)));
            }
            if let Some(points) = d["points"].as_object() {
                for c in l.part.contributes.iter().filter(|c| c.exec.as_ref().is_some_and(|e| e.program == prog)) {
                    let p = c.point.split('@').next().unwrap_or("");
                    if !points.contains_key(p) {
                        out.push(Finding::error(&at, format!("describe of {prog}: the part contributes to {p}, the program names {}", points.keys().cloned().collect::<Vec<_>>().join(", "))));
                    }
                }
            }
        }
    }
    out
}

/// `test provider …`.
pub(crate) fn provider(cli: &Cli, a: &Args, json_out: bool) -> Result<(), Fail> {
    let (cat, _) = load(cli)?;
    let provs = cat.providers();
    let p = provs.get(a.provider).ok_or_else(|| not_found(format!("no provider `{}` (aoex prvd list)", a.provider)))?;
    let ext = p.parts.iter().flat_map(|l| l.part.contributes.iter().map(move |c| (l, c))).find(|(_, c)| c.load == prvd_manifest::Load::External);
    let program = match (a.program, ext) {
        (Some(pr), _) => pr.to_path_buf(),
        (None, Some((l, c))) => {
            let prog = c.exec.as_ref().map(|e| e.program.clone()).unwrap_or_default();
            if Path::new(&prog).is_absolute() { PathBuf::from(prog) } else { l.root().join(prog) }
        }
        (None, None) => return Err(usage(format!("{}: no external contribution — name the program with --program", a.provider))),
    };
    let point = a.point.map(str::to_string).or_else(|| ext.map(|(_, c)| c.point.split('@').next().unwrap_or("").to_string())).unwrap_or_default();
    if a.operation.is_some() && point.is_empty() {
        return Err(usage("--operation needs the point: --point <family.point>"));
    }
    let version = p.parts.first().map(|l| l.part.version.clone()).unwrap_or_default();
    let cases = run_kit(&program.display().to_string(), a, &point)?;
    let failed = cases.iter().filter(|c| !c.pass).count();
    let at = prvd_lifecycle::iso(prvd_lifecycle::now());
    let entry = (failed == 0).then(|| json!({"by": "aoex prvd test provider", "scenario": "conformance kit", "version": version, "status": "in-test"}));
    let record = json!({"provider": a.provider, "program": program.display().to_string(), "version": version, "at": at, "cases": cases, "failed": failed, "certification": entry});
    let dir = prvd_lifecycle::data_dir().join("state").join("prvd").join("conformance");
    let kept = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(dir.join(format!("{}.json", a.provider)), serde_json::to_string_pretty(&record).unwrap_or_default()));
    if json_out {
        emit(&record)?;
    } else {
        let rows: Vec<Value> = cases.iter().map(|c| json!({"case": c.case, "result": if c.skipped { "skipped" } else if c.pass { "pass" } else { "FAIL" }, "said": c.said})).collect();
        print!("{}", table(&["case", "result", "said"], &rows));
        println!("{}: {} case(s), {failed} failed — {}", a.provider, cases.len(), program.display());
        if let Some(e) = &entry {
            println!("certification entry for the part:\n  - {}", serde_yaml::to_string(e).unwrap_or_default().trim_end().replace('\n', "\n    "));
        }
    }
    if let Err(e) = kept {
        eprintln!("aoex prvd: the result was not kept in {}: {e}", dir.display());
    }
    if failed > 0 {
        return Err(Fail { code: 1, error: "conformance-failed", message: format!("{failed} case(s) failed") });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn script(dir: &Path, name: &str, body: &str) -> String {
        // written by another process: a child that another test starts while
        // this one writes would hold the file open, and it could not be run
        let (text, p) = (dir.join(format!("{name}.txt")), dir.join(name));
        std::fs::write(&text, body).unwrap();
        assert!(std::process::Command::new("install").args(["-m", "755"]).arg(&text).arg(&p).status().unwrap().success());
        p.display().to_string()
    }

    const GOOD: &str = r#"#!/usr/bin/env python3
import json, sys
r = json.loads(sys.stdin.read())
def res(o, e, **k):
    print(json.dumps(dict(event="result", outcome=o, exit=e, **k))); sys.exit(e)
if r.get("protocol") != 1: res("refused", 2, error={"id": "PRVD0002E", "message": "protocol"})
v = r["verb"]
if v == "describe": res("ok", 0, data={"provider": "acme", "protocol": [1]})
if v == "check": res("ok", 0)
if v == "invoke":
    print(json.dumps({"event": "progress", "pct": 50})); res("ok", 0, outputs={"job": "1"})
res("refused", 3, error={"id": "PRVD0002E", "message": v + " unsupported"})
"#;

    fn args<'a>() -> Args<'a> {
        Args { provider: "acme", program: None, connection: Some("acme/standin"), operation: Some("run"), point: Some("wfen.runner"), timeout: 20 }
    }

    // tests: test provider
    #[test]
    fn a_conforming_program_passes_every_case() {
        let d = tempfile::tempdir().unwrap();
        let p = script(d.path(), "good", GOOD);
        let cases = run_kit(&p, &args(), "wfen.runner").unwrap();
        assert!(cases.iter().all(|c| c.pass && !c.skipped), "{cases:?}");
        assert_eq!(cases.iter().map(|c| c.case.as_str()).collect::<Vec<_>>(), ["describe", "bad-request", "unknown-handle", "check", "invoke", "framing"]);
    }

    // tests: test provider
    #[test]
    fn what_fails_the_kit() {
        let d = tempfile::tempdir().unwrap();
        // the wrong provider id, a bad request taken, chatter on stdout
        let bad = GOOD.replace(r#""provider": "acme""#, r#""provider": "other""#).replace(r#"if r.get("protocol") != 1: res("refused", 2, error={"id": "PRVD0002E", "message": "protocol"})"#, "print('hello')");
        let p = script(d.path(), "bad", &bad);
        let cases = run_kit(&p, &args(), "wfen.runner").unwrap();
        let failed: Vec<&str> = cases.iter().filter(|c| !c.pass).map(|c| c.case.as_str()).collect();
        assert!(failed.contains(&"describe") && failed.contains(&"bad-request") && failed.contains(&"framing"), "{cases:?}");
        let none = Args { connection: None, operation: None, ..args() };
        let p = script(d.path(), "good", GOOD);
        let cases = run_kit(&p, &none, "").unwrap();
        assert_eq!(cases.iter().filter(|c| c.skipped).count(), 2);
    }

    /// A program that answers nothing is a failed case, not a test that
    /// never ends.
    #[test]
    fn a_program_that_never_answers_fails_in_time() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("mute");
        std::fs::write(&p, "#!/bin/sh\nexec sleep 30\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        let t = std::time::Instant::now();
        let a = Args { provider: "acme", program: None, connection: None, operation: None, point: None, timeout: 1 };
        let cases = run_kit(&p.display().to_string(), &a, "x").unwrap_or_else(|_| panic!("the kit runs"));
        let bad = cases.iter().find(|c| c.case == "bad-request").unwrap();
        assert!(!bad.pass && bad.said.contains("within 1 s"), "{}", bad.said);
        assert!(t.elapsed() < Duration::from_secs(20), "{:?}", t.elapsed());
    }
}
