use super::*;
use std::time::Duration;

fn invoke() -> Request {
    let mut r = Request::new(Verb::Invoke);
    r.point = Some("wfen.runner".into());
    r.operation = Some("sap-xbp-job".into());
    r.params.insert("sap-xbp-job".into(), Value::String("ZJOB".into()));
    r.connection = Some(ConnRef { ty: "sap".into(), name: "PRD".into() });
    r.run = Some(RunCtx { id: "r1".into(), workdir: None, deadline_secs: Some(60) });
    r
}

#[test]
fn a_request_round_trips_and_ignores_unknown_fields() {
    let r = invoke();
    let s = serde_json::to_string(&r).unwrap();
    assert!(s.contains(r#""connection":{"type":"sap","name":"PRD"}"#), "{s}");
    let back: Request = serde_json::from_str(&s).unwrap();
    assert_eq!(back, r);
    let later = r#"{"protocol":1,"verb":"describe","a_field_of_a_later_version":true}"#;
    let d = Request::read_from(later.as_bytes()).unwrap();
    assert_eq!(d.verb, Verb::Describe);
    assert!(d.attach, "attach defaults to true");
}

#[test]
fn the_rules_of_a_request() {
    let mut r = invoke();
    r.protocol = 9;
    assert!(r.validate().unwrap_err().contains("protocol 9"));
    let mut r = invoke();
    r.point = None;
    assert!(r.validate().unwrap_err().contains("needs a point"));
    assert!(Request::new(Verb::Status).validate().unwrap_err().contains("needs a handle"));
    assert!(Request::new(Verb::Check).validate().unwrap_err().contains("needs a connection"));
    let mut r = invoke();
    r.params.insert("password".into(), Value::String("x".into()));
    assert!(r.validate().unwrap_err().contains("carries a secret"));
    let mut r = invoke();
    r.params.insert("password_file".into(), Value::String("/x".into()));
    assert!(r.validate().is_ok(), "a reference is no secret");
    assert!(Request::read_from("not json".as_bytes()).is_err());
}

#[test]
fn events_are_one_line_each_and_strict() {
    let evs = vec![
        Event::Log { stream: "out".into(), line: "a\nb".into() },
        Event::Progress { pct: 40, msg: "half".into() },
        Event::Output { key: "SAP_JOB".into(), value: "ZJOB/123".into() },
        Event::result(Outcome::Ok),
    ];
    let mut buf = Vec::new();
    for e in &evs {
        write_event(&mut buf, e).unwrap();
    }
    let text = String::from_utf8(buf).unwrap();
    assert_eq!(text.lines().count(), 4, "{text}");
    assert!(text.starts_with(r#"{"event":"log","stream":"out","line":"a\nb"}"#), "{text}");
    let back: Vec<Event> = read_events(text.as_bytes()).map(|e| e.unwrap()).collect();
    assert_eq!(back, evs);
    let bad: Vec<_> = read_events("\n{\"event\":\"log\",\"line\":\"x\"}\nnope\n".as_bytes()).collect();
    assert_eq!(bad.len(), 2);
    assert!(bad[0].is_ok());
    assert!(bad[1].as_ref().unwrap_err().starts_with("line 3:"), "{bad:?}");
    // stream defaults to out
    let e: Event = serde_json::from_str(r#"{"event":"log","line":"x"}"#).unwrap();
    assert_eq!(e, Event::Log { stream: "out".into(), line: "x".into() });
}

#[test]
fn outcomes_and_exit_codes() {
    for (o, c) in [(Outcome::Ok, 0), (Outcome::Warn, 0), (Outcome::Failed, 1), (Outcome::Refused, 2), (Outcome::Timeout, 124), (Outcome::Cancelled, 130)] {
        assert_eq!(o.exit_code(), c, "{o:?}");
    }
    assert_eq!(Outcome::from_exit(3), Outcome::Refused);
    assert_eq!(Outcome::from_exit(130), Outcome::Cancelled);
    assert_eq!(Outcome::from_exit(7), Outcome::Failed);
    assert_eq!(negotiate(&[1, 2], &[2, 3]), Some(2));
    assert_eq!(negotiate(&[1], &[2]), None);
}

#[test]
fn line_mode_markers() {
    let m = line_markers("noise\nX_JOB=ZJOB/42\nX_STATUS=F\n  X_OUTCOME=ok\nX_lower=no\nY_JOB=no\n");
    assert_eq!(m.len(), 3);
    assert_eq!(m["JOB"], "ZJOB/42");
    assert_eq!(m["OUTCOME"], "ok");
}

#[test]
fn serve_writes_the_result_last_and_returns_its_code() {
    let req = serde_json::to_string(&invoke()).unwrap();
    let mut out = Vec::new();
    let code = serve(req.as_bytes(), &mut out, |r, em| {
        em.log(format!("job {}", r.params["sap-xbp-job"]));
        em.output("SAP_JOB", "ZJOB/1");
        Event::result(Outcome::Cancelled)
    });
    assert_eq!(code, 130);
    let evs: Vec<Event> = read_events(&out[..]).map(|e| e.unwrap()).collect();
    assert_eq!(evs.len(), 3);
    assert!(matches!(evs[2], Event::Result { outcome: Outcome::Cancelled, exit: 130, .. }));
    // a broken request: refused, with its message id
    let mut out = Vec::new();
    let code = serve(r#"{"protocol":1,"verb":"invoke"}"#.as_bytes(), &mut out, |_, _| unreachable!());
    assert_eq!(code, 2);
    let s = String::from_utf8(out).unwrap();
    assert!(s.contains("PRVD0002E") && s.contains("needs a point"), "{s}");
    // no result from the handler: failed
    let mut out = Vec::new();
    let code = serve(r#"{"protocol":1,"verb":"describe"}"#.as_bytes(), &mut out, |_, _| Event::Output { key: "a".into(), value: "b".into() });
    assert_eq!(code, 1);
    assert!(String::from_utf8(out).unwrap().contains("PRVD0003E"));
}

fn sh(script: &str) -> (String, Vec<String>) {
    ("sh".into(), vec!["-c".into(), script.into()])
}

#[test]
fn call_a_program() {
    let (p, a) = sh(r#"read -r req; case "$req" in *'"verb":"invoke"'*) ;; *) exit 2;; esac
echo '{"event":"log","line":"started"}'
echo 'diagnostics' >&2
echo '{"event":"output","key":"JOB","value":"42"}'
echo '{"event":"result","outcome":"warn","exit":0}'"#);
    let mut seen = 0;
    let o = call(&p, &a, &invoke(), Some(Duration::from_secs(20)), Duration::from_secs(1), |_| seen += 1).unwrap();
    assert_eq!(seen, 3);
    assert_eq!(o.events.len(), 2);
    assert_eq!((o.outcome, o.exit, o.missing_result), (Outcome::Warn, 0, false));
    assert_eq!(o.stderr.trim(), "diagnostics");
}

#[test]
fn call_without_a_result_takes_the_exit_code() {
    let (p, a) = sh("cat >/dev/null; exit 3");
    let o = call(&p, &a, &invoke(), None, Duration::from_secs(1), |_| {}).unwrap();
    assert_eq!((o.outcome, o.exit, o.missing_result), (Outcome::Refused, 3, true));
}

#[test]
fn call_refuses_bad_framing_and_a_bad_request() {
    let (p, a) = sh("cat >/dev/null; echo 'X_JOB=1'");
    assert!(matches!(call(&p, &a, &invoke(), None, Duration::from_secs(1), |_| {}), Err(CallError::Framing(_))));
    let mut r = invoke();
    r.params.insert("api_key".into(), Value::String("k".into()));
    assert!(matches!(call(&p, &a, &r, None, Duration::from_secs(1), |_| {}), Err(CallError::Request(_))));
    assert!(matches!(call("/nonexistent/provider", &[], &invoke(), None, Duration::from_secs(1), |_| {}), Err(CallError::Spawn(_))));
}

#[test]
fn call_past_its_deadline_is_terminated() {
    let (p, a) = sh("trap 'exit 130' TERM; cat >/dev/null; while :; do sleep 0.05; done");
    let t = std::time::Instant::now();
    let o = call(&p, &a, &invoke(), Some(Duration::from_millis(300)), Duration::from_secs(5), |_| {}).unwrap();
    assert_eq!((o.outcome, o.exit), (Outcome::Timeout, 124));
    assert!(t.elapsed() < Duration::from_secs(4), "SIGTERM was honoured within the grace");
}
