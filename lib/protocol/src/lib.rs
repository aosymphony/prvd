//! THE PROVIDER PROTOCOL (ao-ao/docs/md/provider-concept.md §2.6, ruled
//! 2026-10-19) — how a host family calls an EXTERNAL contribution, a
//! program, since Rust has no stable plugin ABI.
//!
//! * one process per call: the request is ONE JSON object on stdin;
//! * the events are JSON Lines on stdout, the last one a `result`; stderr
//!   carries free diagnostics, which the host records;
//! * the exit code: 0 ok or warn · 1 failed · 2 usage or refused · 3 no
//!   such object / unsupported · 124 timed out · 130 cancelled.
//!
//! No socket, no daemon: a detached call is resumed by its handle after an
//! engine restart (`status`, `logs`, `cancel`). A request never carries a
//! secret — only a connection reference; the provider resolves it itself.
//! The protocol is one integer (`describe` lists what a program speaks, the
//! host picks the highest common one); fields are additive and unknown
//! fields are ignored.

use std::collections::BTreeMap;
use std::io::{BufRead, Read, Write};

use serde::{Deserialize, Serialize};
use serde_json::Value;

mod client;
pub mod limits;
mod server;

pub use client::{call, call_limited, CallError, CallOutput};
pub use limits::{Limits, Placement};
pub use server::{serve, Emitter};

/// The protocol versions this crate speaks.
pub const PROTOCOL: &[u32] = &[1];

/// THE UNIFORM LIST PATH (`list`: point, kind → items) and the operation
/// `probe` (is the system reachable): the host's calls and the provider's
/// answers.
pub mod list;
/// THE SETTINGS of external providers (`prvd.external.cancel-grace-secs`,
/// `prvd.external.allow`): read where an external program is called.
pub mod policy;

/// The exit codes.
pub mod exit {
    pub const OK: i32 = 0;
    pub const FAILED: i32 = 1;
    pub const USAGE: i32 = 2;
    pub const UNSUPPORTED: i32 = 3;
    pub const TIMEOUT: i32 = 124;
    pub const CANCELLED: i32 = 130;
}

/// The verbs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verb {
    /// the manifest part + the protocol versions + the points' contracts
    Describe,
    /// a connection's logon or ping — never a write
    Check,
    /// do the work at a point: an event stream ending in `result`
    Invoke,
    /// a detached call's phase
    Status,
    /// cancel a detached call
    Cancel,
    /// a detached call's log, from an offset, optionally following
    Logs,
    /// the objects of a kind (jobs, snapshots, instances)
    List,
}

impl Verb {
    pub fn as_str(self) -> &'static str {
        match self {
            Verb::Describe => "describe",
            Verb::Check => "check",
            Verb::Invoke => "invoke",
            Verb::Status => "status",
            Verb::Cancel => "cancel",
            Verb::Logs => "logs",
            Verb::List => "list",
        }
    }
}

/// A connection reference: `<type>/<name>` — never a secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnRef {
    #[serde(rename = "type")]
    pub ty: String,
    pub name: String,
}

/// The run an `invoke` belongs to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunCtx {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workdir: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deadline_secs: Option<u64>,
}

/// One request (stdin). Unknown fields are ignored.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    /// the protocol version the host chose
    pub protocol: u32,
    pub verb: Verb,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operation: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection: Option<ConnRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<RunCtx>,
    /// invoke: wait for the end (true, the default) or return a handle early
    #[serde(default = "yes")]
    pub attach: bool,
    /// status · cancel · logs: the detached call
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle: Option<String>,
    /// logs: from this offset
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<u64>,
    /// logs: keep following
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub follow: bool,
    /// list: the kind of object
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

fn yes() -> bool {
    true
}

impl Request {
    pub fn new(verb: Verb) -> Request {
        Request {
            protocol: 1,
            verb,
            point: None,
            operation: None,
            params: BTreeMap::new(),
            connection: None,
            run: None,
            attach: true,
            handle: None,
            from: None,
            follow: false,
            kind: None,
        }
    }

    /// The rules of a request: a known protocol, what each verb needs, and
    /// no secret among the params (only a connection reference).
    pub fn validate(&self) -> Result<(), String> {
        if !PROTOCOL.contains(&self.protocol) {
            return Err(format!("protocol {} is not spoken here (speaks {PROTOCOL:?})", self.protocol));
        }
        let need = |v: bool, what: &str| if v { Ok(()) } else { Err(format!("{} needs {what}", self.verb.as_str())) };
        match self.verb {
            Verb::Invoke => {
                need(self.point.is_some(), "a point")?;
                need(self.operation.is_some(), "an operation")?;
            }
            Verb::Status | Verb::Cancel | Verb::Logs => need(self.handle.is_some(), "a handle")?,
            Verb::Check => need(self.connection.is_some(), "a connection")?,
            Verb::List => need(self.kind.is_some(), "a kind")?,
            Verb::Describe => {}
        }
        if let Some(k) = self.params.keys().find(|k| secret_like(k)) {
            return Err(format!("param `{k}` carries a secret — a request names a connection, the provider resolves its secrets"));
        }
        Ok(())
    }

    /// Read the request from stdin (the whole of it: one JSON object).
    pub fn read_from(mut r: impl Read) -> Result<Request, String> {
        let mut s = String::new();
        r.read_to_string(&mut s).map_err(|e| format!("read the request: {e}"))?;
        let req: Request = serde_json::from_str(s.trim()).map_err(|e| format!("the request is not one JSON object of the protocol: {e}"))?;
        req.validate()?;
        Ok(req)
    }
}

/// A param name that carries a secret: the fleet's one secret-name rule
/// (fndn_prim::secret::is_secret_name, semantics owned by safe).
pub(crate) fn secret_like(k: &str) -> bool {
    fndn_prim::secret::is_secret_name(k)
}

/// How a call ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Ok,
    Warn,
    Failed,
    Cancelled,
    Timeout,
    Refused,
}

impl Outcome {
    /// The exit code that goes with it.
    pub fn exit_code(self) -> i32 {
        match self {
            Outcome::Ok | Outcome::Warn => exit::OK,
            Outcome::Failed => exit::FAILED,
            Outcome::Refused => exit::USAGE,
            Outcome::Timeout => exit::TIMEOUT,
            Outcome::Cancelled => exit::CANCELLED,
        }
    }

    /// The outcome an exit code means when no `result` event came.
    pub fn from_exit(code: i32) -> Outcome {
        match code {
            exit::OK => Outcome::Ok,
            exit::USAGE | exit::UNSUPPORTED => Outcome::Refused,
            exit::TIMEOUT => Outcome::Timeout,
            exit::CANCELLED => Outcome::Cancelled,
            _ => Outcome::Failed,
        }
    }
}

/// An error in a result: an id from the msgh message catalogue and its text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorInfo {
    pub id: String,
    pub message: String,
}

/// One event (a line of stdout).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "lowercase")]
pub enum Event {
    Log {
        #[serde(default = "out")]
        stream: String,
        line: String,
    },
    Progress {
        pct: u8,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        msg: String,
    },
    Output {
        key: String,
        value: String,
    },
    Result {
        outcome: Outcome,
        exit: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        handle: Option<String>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        outputs: BTreeMap<String, Value>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<ErrorInfo>,
        /// verb-specific data: describe's manifest, status's phase, list's items
        #[serde(default, skip_serializing_if = "Option::is_none")]
        data: Option<Value>,
    },
}

fn out() -> String {
    "out".into()
}

impl Event {
    /// The event as one line (no newline inside: JSON escapes it).
    pub fn to_line(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| r#"{"event":"log","stream":"err","line":"unencodable event"}"#.into())
    }

    /// A `result` with its exit code.
    pub fn result(outcome: Outcome) -> Event {
        Event::Result { outcome, exit: outcome.exit_code(), handle: None, outputs: BTreeMap::new(), error: None, data: None }
    }

    pub fn is_result(&self) -> bool {
        matches!(self, Event::Result { .. })
    }
}

/// Write one event as a line and flush (the host reads as it comes).
pub fn write_event(mut w: impl Write, e: &Event) -> std::io::Result<()> {
    writeln!(w, "{}", e.to_line())?;
    w.flush()
}

/// Read the events of a stream: one per line, blank lines skipped. A line
/// that is no event is an error naming its number — the framing is strict.
pub fn read_events(r: impl BufRead) -> impl Iterator<Item = Result<Event, String>> {
    r.lines().enumerate().filter_map(|(i, l)| match l {
        Err(e) => Some(Err(format!("line {}: {e}", i + 1))),
        Ok(l) if l.trim().is_empty() => None,
        Ok(l) => Some(serde_json::from_str::<Event>(&l).map_err(|e| format!("line {}: not an event of the protocol: {e}", i + 1))),
    })
}

/// The protocol version both sides speak — the highest common one.
pub fn negotiate(host: &[u32], provider: &[u32]) -> Option<u32> {
    host.iter().filter(|v| provider.contains(v)).max().copied()
}

/// LINE MODE (`protocol: line`): a plain script as a provider — the exit
/// code plus marker lines `X_JOB=`, `X_STATUS=`, `X_OUTCOME=` (and any
/// `X_<KEY>=`) as wfen's hand-over reads them. Returns the markers.
pub fn line_markers(stdout: &str) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    for l in stdout.lines() {
        if let Some((k, v)) = l.trim().split_once('=') {
            if let Some(k) = k.strip_prefix("X_") {
                if !k.is_empty() && k.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_') {
                    m.insert(k.to_string(), v.to_string());
                }
            }
        }
    }
    m
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod prim_names_diff;
