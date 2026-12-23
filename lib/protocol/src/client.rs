//! The host's side: call a provider program once.

use std::io::{BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::{read_events, Event, Outcome, Request};

/// What one call produced.
#[derive(Debug, Clone)]
pub struct CallOutput {
    /// every event before the result, in order
    pub events: Vec<Event>,
    /// the `result` event (synthesised from the exit code when the program
    /// wrote none — then `missing_result` is true)
    pub result: Event,
    pub missing_result: bool,
    pub outcome: Outcome,
    /// the program's exit code (124 when the host timed it out)
    pub exit: i32,
    /// the program's stderr (free diagnostics, recorded)
    pub stderr: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallError {
    /// the request breaks the protocol (not sent)
    Request(String),
    /// the program could not be started
    Spawn(String),
    /// a stdout line that is no event — the framing is strict
    Framing(String),
}

impl std::fmt::Display for CallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CallError::Request(m) => write!(f, "the request: {m}"),
            CallError::Spawn(m) => write!(f, "start the provider: {m}"),
            CallError::Framing(m) => write!(f, "the provider's output: {m}"),
        }
    }
}

impl std::error::Error for CallError {}

/// Call `program args…` with `req`: the request on stdin, the events read
/// as they come (`on_event` sees each one), the exit code mapped. A call
/// past `deadline` gets SIGTERM, then after `grace` SIGKILL; it ends
/// `timeout` (124). The child gets the host's environment.
pub fn call(
    program: &str,
    args: &[String],
    req: &Request,
    deadline: Option<Duration>,
    grace: Duration,
    mut on_event: impl FnMut(&Event),
) -> Result<CallOutput, CallError> {
    req.validate().map_err(CallError::Request)?;
    let body = serde_json::to_string(req).map_err(|e| CallError::Request(e.to_string()))?;
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| CallError::Spawn(format!("{program}: {e}")))?;
    {
        let mut stdin = child.stdin.take().expect("piped stdin");
        // a program that does not read its request is its own failure
        let _ = stdin.write_all(body.as_bytes());
    }
    let stdout = child.stdout.take().expect("piped stdout");
    let mut stderr = child.stderr.take().expect("piped stderr");
    let err_reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stderr.read_to_string(&mut s);
        s
    });
    let (tx, rx) = mpsc::channel();
    let out_reader = std::thread::spawn(move || {
        for ev in read_events(BufReader::new(stdout)) {
            if tx.send(ev).is_err() {
                break;
            }
        }
    });

    let started = Instant::now();
    let mut events = Vec::new();
    let mut result = None;
    let mut framing = None;
    let mut timed_out = false;
    loop {
        let wait = match deadline {
            Some(d) => match d.checked_sub(started.elapsed()) {
                Some(left) => left,
                None => {
                    timed_out = true;
                    break;
                }
            },
            None => Duration::from_secs(3600),
        };
        match rx.recv_timeout(wait) {
            Ok(Ok(ev)) => {
                on_event(&ev);
                if ev.is_result() {
                    result = Some(ev);
                } else {
                    events.push(ev);
                }
            }
            Ok(Err(e)) => {
                framing.get_or_insert(e);
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if deadline.is_some() {
                    timed_out = true;
                    break;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    if timed_out {
        terminate(&mut child, grace);
    }
    let status = child.wait().map_err(|e| CallError::Spawn(e.to_string()))?;
    let _ = out_reader.join();
    // events that were still in flight
    while let Ok(ev) = rx.try_recv() {
        match ev {
            Ok(ev) if ev.is_result() => result = Some(ev),
            Ok(ev) => events.push(ev),
            Err(e) => {
                framing.get_or_insert(e);
            }
        }
    }
    let stderr = err_reader.join().unwrap_or_default();
    if let Some(f) = framing {
        return Err(CallError::Framing(f));
    }
    let exit = if timed_out { crate::exit::TIMEOUT } else { status.code().unwrap_or(crate::exit::FAILED) };
    let missing_result = result.is_none();
    let result = match result {
        Some(r) if !timed_out => r,
        _ => Event::result(Outcome::from_exit(exit)),
    };
    let outcome = match &result {
        Event::Result { outcome, .. } => *outcome,
        _ => Outcome::Failed,
    };
    Ok(CallOutput { events, result, missing_result, outcome, exit, stderr })
}

/// [`call`] within `limits` ([`crate::limits`]): the program in a transient
/// systemd scope with its CPU, memory and task caps, in `at`'s slice, without
/// a network unless the limits allow it. Limits that cannot be enforced
/// (no `systemd-run`, no `unshare`) refuse the call: it never runs unlimited.
#[allow(clippy::too_many_arguments)]
pub fn call_limited(
    program: &str,
    args: &[String],
    req: &Request,
    limits: &crate::Limits,
    at: &crate::Placement,
    deadline: Option<Duration>,
    grace: Duration,
    on_event: impl FnMut(&Event),
) -> Result<CallOutput, CallError> {
    let (prog, argv) = crate::limits::wrap(program, args, limits, at).map_err(CallError::Request)?;
    if prog != program {
        let found = std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(&prog).is_file()));
        if !found {
            return Err(CallError::Spawn(format!("{program}: its limits need `{prog}`, which is not on the PATH — the call is refused, never run unlimited")));
        }
    }
    call(&prog, &argv, req, deadline, grace, on_event)
}

/// SIGTERM, a grace period for the provider to abort its remote work,
/// then SIGKILL.
fn terminate(child: &mut std::process::Child, grace: Duration) {
    #[cfg(unix)]
    {
        // Safety: a plain syscall on our own child's pid.
        unsafe {
            libc::kill(child.id() as i32, libc::SIGTERM);
        }
        let until = Instant::now() + grace;
        while Instant::now() < until {
            if let Ok(Some(_)) = child.try_wait() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    let _ = grace;
    let _ = child.kill();
}
