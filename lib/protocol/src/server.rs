//! The provider's side: read the request, emit events, end with a result.

use std::io::{Read, Write};

use crate::{write_event, ErrorInfo, Event, Outcome, Request};

/// Writes the events of one call (stdout in a provider program).
pub struct Emitter<W: Write> {
    out: W,
}

impl<W: Write> Emitter<W> {
    pub fn new(out: W) -> Self {
        Emitter { out }
    }
    pub fn log(&mut self, line: impl Into<String>) {
        let _ = write_event(&mut self.out, &Event::Log { stream: "out".into(), line: line.into() });
    }
    pub fn progress(&mut self, pct: u8, msg: impl Into<String>) {
        let _ = write_event(&mut self.out, &Event::Progress { pct: pct.min(100), msg: msg.into() });
    }
    pub fn output(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let _ = write_event(&mut self.out, &Event::Output { key: key.into(), value: value.into() });
    }
    fn finish(&mut self, e: &Event) {
        let _ = write_event(&mut self.out, e);
    }
}

/// Serve one call: read the request from `input`, hand it to `handler`
/// with an [`Emitter`] on `output`, write the handler's `result` last and
/// return the exit code for the process. A request that breaks the
/// protocol ends `refused` (2) with `PRVD0002E`; a handler that returns
/// anything but a result ends `failed` with `PRVD0003E`.
pub fn serve<R: Read, W: Write>(input: R, output: W, handler: impl FnOnce(&Request, &mut Emitter<W>) -> Event) -> i32 {
    let mut em = Emitter::new(output);
    let req = match Request::read_from(input) {
        Ok(r) => r,
        Err(m) => {
            let mut e = Event::result(Outcome::Refused);
            if let Event::Result { error, .. } = &mut e {
                *error = Some(ErrorInfo { id: "PRVD0002E".into(), message: m });
            }
            em.finish(&e);
            return crate::exit::USAGE;
        }
    };
    let mut res = handler(&req, &mut em);
    if !res.is_result() {
        res = Event::result(Outcome::Failed);
        if let Event::Result { error, .. } = &mut res {
            *error = Some(ErrorInfo { id: "PRVD0003E".into(), message: "the provider ended without a result".into() });
        }
    }
    let code = match &mut res {
        Event::Result { outcome, exit, .. } => {
            // the exit code follows the outcome, except the one case the
            // outcome cannot tell: 3, no such object / unsupported
            if !(*outcome == Outcome::Refused && *exit == crate::exit::UNSUPPORTED) {
                *exit = outcome.exit_code();
            }
            *exit
        }
        _ => crate::exit::FAILED,
    };
    em.finish(&res);
    code
}
