//! A SERVER'S POWER THROUGH ITS BMC — the library a fence is built on.
//!
//! What a family needs to prove a failed host off, or to switch it off,
//! through the BMC's Redfish service (DMTF DSP0266, `ComputerSystem`):
//!
//! - [`system`]: the computer system the BMC manages — its `PowerState`, its
//!   UUID, and the reset action it offers (a read);
//! - [`reset`]: one `ComputerSystem.Reset` action (`ForceOff`,
//!   `GracefulShutdown`, `ForceRestart` …) — the only request of this crate
//!   that changes anything on a BMC;
//! - [`power_off`]: switch the system off and PROVE it: only the BMC's own
//!   answer `PowerState: Off`, read after the action, counts. A state
//!   between (`PoweringOff`), no answer, another system than the one named:
//!   not proven, an error.
//!
//! Every request that reads or changes the power is handed to the caller's
//! audit function as an [`Act`] the moment it has its answer, so the caller
//! writes one audit line per act in its own journal. With `dry_run` nothing
//! is posted: the acts say what would be.
//!
//! [`blocking::Bmc`] is the same for a caller without an async runtime (a
//! command-line tool's fence path).
//!
//! No command of prvd or disc reaches this module: discovery stays read-only.

use std::time::Duration;

use serde_json::{json, Value};

use crate::client::Client;

/// A system's `PowerState`. Only [`PowerState::Off`] proves a host off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PowerState {
    On,
    Off,
    PoweringOn,
    PoweringOff,
    Paused,
    /// a word this crate does not know, or none: it proves nothing
    Unknown(String),
}

impl PowerState {
    pub fn of(word: &str) -> Self {
        match word {
            "On" => Self::On,
            "Off" => Self::Off,
            "PoweringOn" => Self::PoweringOn,
            "PoweringOff" => Self::PoweringOff,
            "Paused" => Self::Paused,
            w => Self::Unknown(w.to_string()),
        }
    }

    /// The service's own word (`unknown` where it gave none).
    pub fn as_str(&self) -> &str {
        match self {
            Self::On => "On",
            Self::Off => "Off",
            Self::PoweringOn => "PoweringOn",
            Self::PoweringOff => "PoweringOff",
            Self::Paused => "Paused",
            Self::Unknown(w) if w.is_empty() => "unknown",
            Self::Unknown(w) => w,
        }
    }

    pub fn is_off(&self) -> bool {
        *self == Self::Off
    }
}

impl std::fmt::Display for PowerState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A `ResetType` of the `ComputerSystem.Reset` action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetType {
    /// power off at once, the operating system is not asked
    ForceOff,
    /// ask the operating system to shut down, then power off
    GracefulShutdown,
    /// power off and on again at once
    ForceRestart,
    /// shut down, then power on again
    GracefulRestart,
    /// power off, then on again (a cold start)
    PowerCycle,
    /// power on
    On,
}

impl ResetType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ForceOff => "ForceOff",
            Self::GracefulShutdown => "GracefulShutdown",
            Self::ForceRestart => "ForceRestart",
            Self::GracefulRestart => "GracefulRestart",
            Self::PowerCycle => "PowerCycle",
            Self::On => "On",
        }
    }
}

impl std::fmt::Display for ResetType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Which of the service's systems is meant. A BMC of one server has one; an
/// enclosure's manager has one per blade, and the wrong one must never be
/// switched off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which<'a> {
    /// the service's one system; a service with several is refused
    Only,
    /// the system with this UUID (the SMBIOS UUID; upper and lower case alike)
    Uuid(&'a str),
    /// the system with this `Id` (the last part of its URI)
    Id(&'a str),
}

/// One computer system as its BMC describes it now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct System {
    /// its `@odata.id` (`/redfish/v1/Systems/1`)
    pub uri: String,
    pub id: String,
    /// its UUID in lower case; empty where the service names none
    pub uuid: String,
    pub serial: String,
    pub power: PowerState,
    /// the target of its `ComputerSystem.Reset` action; none = the service
    /// offers no reset of this system
    pub reset_target: Option<String>,
    /// the reset types the service says it accepts; empty = it does not say
    pub reset_allowed: Vec<String>,
}

impl System {
    fn of(uri: &str, body: &Value) -> Self {
        let text = |k: &str| body[k].as_str().unwrap_or("").trim().to_string();
        let action = &body["Actions"]["#ComputerSystem.Reset"];
        Self {
            uri: uri.to_string(),
            id: Some(text("Id")).filter(|i| !i.is_empty()).unwrap_or_else(|| uri.trim_end_matches('/').rsplit('/').next().unwrap_or("").to_string()),
            uuid: text("UUID").to_ascii_lowercase(),
            serial: text("SerialNumber"),
            power: PowerState::of(body["PowerState"].as_str().unwrap_or("")),
            reset_target: action["target"].as_str().map(str::to_string),
            reset_allowed: action["ResetType@Redfish.AllowableValues"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default(),
        }
    }
}

/// One request that read or changed the power, with its answer — an audit
/// line of the caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Act {
    /// `read` (a GET of the system) or `reset` (the action's POST)
    pub kind: &'static str,
    pub method: &'static str,
    /// the service and the resource: `https://bmc1/redfish/v1/Systems/1`
    pub url: String,
    /// what was posted (`{"ResetType":"ForceOff"}`); none for a read
    pub body: Option<String>,
    /// true: nothing was sent, the act says what would be
    pub dry_run: bool,
    /// `PowerState Off`, `accepted`, or why not
    pub outcome: Result<String, String>,
}

impl Act {
    /// One line: `POST https://bmc1/…/ComputerSystem.Reset {"ResetType":"ForceOff"} → accepted`.
    pub fn line(&self) -> String {
        let body = self.body.as_deref().map(|b| format!(" {b}")).unwrap_or_default();
        let (arrow, text) = match &self.outcome {
            Ok(t) => ("→", t.as_str()),
            Err(t) => ("→ FAILED:", t.as_str()),
        };
        format!("{}{} {}{body} {arrow} {text}", if self.dry_run { "would " } else { "" }, self.method, self.url)
    }
}

/// Where the acts go. `Send`, so that the caller's future stays `Send`.
pub type Audit<'a> = &'a mut (dyn FnMut(&Act) + Send);

/// An audit function that keeps nothing.
pub fn no_audit(_: &Act) {}

async fn read_system(c: &mut Client, uri: &str, audit: Audit<'_>) -> Result<System, String> {
    let r = c.get(uri).await.map(|body| System::of(uri, &body));
    audit(&Act {
        kind: "read",
        method: "GET",
        url: format!("{}{uri}", c.endpoint()),
        body: None,
        dry_run: false,
        outcome: r.as_ref().map(|s| format!("PowerState {}", s.power)).map_err(String::clone),
    });
    r
}

/// The system `which` names, as the BMC describes it now (reads only).
pub async fn system(c: &mut Client, which: Which<'_>, audit: Audit<'_>) -> Result<System, String> {
    let list = c.get("/redfish/v1/Systems").await?;
    let uris: Vec<String> = list["Members"].as_array().map(|m| m.iter().filter_map(|x| x["@odata.id"].as_str().map(str::to_string)).collect()).unwrap_or_default();
    if uris.is_empty() {
        return Err(format!("{}: the service names no system", c.endpoint()));
    }
    let last = |u: &str| u.trim_end_matches('/').rsplit('/').next().unwrap_or("").to_string();
    match which {
        Which::Only if uris.len() == 1 => read_system(c, &uris[0], audit).await,
        Which::Only => Err(format!(
            "{}: the service manages {} systems ({}) — name the one that is meant by its UUID or its id",
            c.endpoint(),
            uris.len(),
            uris.iter().map(|u| last(u)).collect::<Vec<_>>().join(", ")
        )),
        Which::Id(id) => match uris.iter().find(|u| last(u) == id) {
            Some(u) => read_system(c, u, audit).await,
            None => Err(format!("{}: no system {id} (it names {})", c.endpoint(), uris.iter().map(|u| last(u)).collect::<Vec<_>>().join(", "))),
        },
        Which::Uuid(want) => {
            let want = want.trim().to_ascii_lowercase();
            let mut seen = Vec::new();
            for u in &uris {
                let s = read_system(c, u, audit).await?;
                if !s.uuid.is_empty() && s.uuid == want {
                    return Ok(s);
                }
                seen.push(if s.uuid.is_empty() { "none".to_string() } else { s.uuid });
            }
            Err(format!("{}: no system with the UUID {want} (it manages {})", c.endpoint(), seen.join(", ")))
        }
    }
}

/// The power state of the system at `uri` now (one read).
pub async fn power_state(c: &mut Client, uri: &str, audit: Audit<'_>) -> Result<PowerState, String> {
    read_system(c, uri, audit).await.map(|s| s.power)
}

/// ONE RESET ACTION on `sys`. Refused before anything is sent where the
/// service offers no reset of the system or does not list `kind` among the
/// types it accepts. `dry_run`: nothing is sent, the act says what would be.
pub async fn reset(c: &mut Client, sys: &System, kind: ResetType, dry_run: bool, audit: Audit<'_>) -> Result<(), String> {
    let target = sys.reset_target.clone().ok_or_else(|| format!("{}{}: the service offers no reset of this system", c.endpoint(), sys.uri))?;
    if !sys.reset_allowed.is_empty() && !sys.reset_allowed.iter().any(|a| a == kind.as_str()) {
        return Err(format!("{}{}: the service does not accept the reset {kind} (it accepts {})", c.endpoint(), sys.uri, sys.reset_allowed.join(", ")));
    }
    let body = json!({ "ResetType": kind.as_str() });
    let r = if dry_run { Ok(()) } else { c.post(&target, &body).await.map(|_| ()) };
    audit(&Act {
        kind: "reset",
        method: "POST",
        url: format!("{}{target}", c.endpoint()),
        body: Some(body.to_string()),
        dry_run,
        outcome: r.as_ref().map(|_| if dry_run { "not sent (dry run)".to_string() } else { "accepted".to_string() }).map_err(String::clone),
    });
    r
}

/// How [`power_off`] goes about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerOff {
    /// ask the operating system first (`GracefulShutdown`) and give it this
    /// long before the power is forced off; none = `ForceOff` at once (a
    /// fence: the host is failed, its operating system is not to be waited
    /// for)
    pub graceful: Option<Duration>,
    /// how long the BMC has to answer `Off` after `ForceOff`
    pub confirm: Duration,
    /// the pause between two reads of the power state
    pub poll: Duration,
    /// read and report only: no reset is sent
    pub dry_run: bool,
}

impl Default for PowerOff {
    fn default() -> Self {
        Self { graceful: None, confirm: Duration::from_secs(60), poll: Duration::from_secs(1), dry_run: false }
    }
}

/// What [`power_off`] found and did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proof {
    /// the system as it was read first
    pub system: System,
    /// its power state at the end: `Off`, or with `dry_run` what it is now
    pub power: PowerState,
    /// the resets sent, in their order (with `dry_run`: that would be sent)
    pub resets: Vec<ResetType>,
    pub dry_run: bool,
}

impl Proof {
    /// True only when the BMC answered `Off` — a dry run of a system that
    /// is on proves nothing.
    pub fn off(&self) -> bool {
        self.power.is_off()
    }
}

/// Poll the system until it is off or `within` is over. A read that fails
/// on the way is tried again (a BMC is slow while it switches); the state
/// at the deadline is the answer.
async fn until_off(c: &mut Client, uri: &str, within: Duration, poll: Duration, audit: Audit<'_>) -> Result<PowerState, String> {
    let end = tokio::time::Instant::now() + within;
    loop {
        // the budget guards a walk through linked resources; this is one
        // resource, asked until the time is over
        let spent = c.requests;
        let r = power_state(c, uri, audit).await;
        c.requests = spent;
        if matches!(r, Ok(PowerState::Off)) || tokio::time::Instant::now() >= end {
            return r;
        }
        tokio::time::sleep(poll.max(Duration::from_millis(10))).await;
    }
}

/// SWITCH `which` OFF AND PROVE IT. Ok is the proof: the BMC answered
/// `PowerState: Off` (with `dry_run`: what it answers now and what would be
/// sent; see [`Proof::off`]). A system already off is proven by its read
/// alone, nothing is sent. Every read and every reset is an [`Act`] of
/// `audit`.
pub async fn power_off(c: &mut Client, which: Which<'_>, how: &PowerOff, audit: Audit<'_>) -> Result<Proof, String> {
    let sys = system(c, which, audit).await?;
    if sys.power.is_off() {
        return Ok(Proof { power: PowerState::Off, system: sys, resets: Vec::new(), dry_run: how.dry_run });
    }
    let mut resets = Vec::new();
    let mut power = sys.power.clone();
    if let Some(grace) = how.graceful {
        // a service that does not offer the graceful way is forced at once
        match reset(c, &sys, ResetType::GracefulShutdown, how.dry_run, audit).await {
            Ok(()) => {
                resets.push(ResetType::GracefulShutdown);
                if !how.dry_run {
                    power = until_off(c, &sys.uri, grace, how.poll, audit).await.unwrap_or(power);
                }
            }
            Err(_) if sys.reset_target.is_some() => {}
            Err(e) => return Err(e),
        }
    }
    if !power.is_off() {
        reset(c, &sys, ResetType::ForceOff, how.dry_run, audit).await?;
        resets.push(ResetType::ForceOff);
        if !how.dry_run {
            power = until_off(c, &sys.uri, how.confirm, how.poll, audit).await?;
        }
    }
    if how.dry_run || power.is_off() {
        return Ok(Proof { system: sys, power, resets, dry_run: how.dry_run });
    }
    Err(format!("{}{}: not off {} s after {} — its power state is {power}", c.endpoint(), sys.uri, how.confirm.as_secs(), resets.last().map(|r| r.as_str()).unwrap_or("the reset")))
}

/// The same for a caller without an async runtime.
pub mod blocking {
    use super::{Audit, PowerOff, PowerState, Proof, ResetType, System, Which};
    use crate::client::{base_url, Client, Credentials, Fingerprint, Trust};
    use std::time::Duration;

    /// One BMC's Redfish service and a runtime of its own (one thread, the
    /// caller's). Not to be used inside an async runtime.
    pub struct Bmc {
        rt: tokio::runtime::Runtime,
        client: Client,
    }

    fn runtime() -> Result<tokio::runtime::Runtime, String> {
        tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| format!("redfish client: {e}"))
    }

    impl Bmc {
        /// The service at `endpoint` (`https://host[:port]`; a bare
        /// `host[:port]` is HTTPS; `http://` for a loopback address only),
        /// its certificate trusted as `trust` says, `timeout` per request.
        pub fn connect(endpoint: &str, creds: Option<Credentials>, trust: &Trust, timeout: Duration) -> Result<Self, String> {
            let rt = runtime()?;
            // the client is built inside the runtime: its connection pool belongs to it
            let client = {
                let _in = rt.enter();
                Client::with_trust(base_url(endpoint)?, creds, trust, timeout)?
            };
            Ok(Self { rt, client })
        }

        /// The service's base URL (`https://host:port`).
        pub fn endpoint(&self) -> String {
            self.client.endpoint()
        }

        pub fn system(&mut self, which: Which<'_>, audit: Audit<'_>) -> Result<System, String> {
            self.rt.block_on(super::system(&mut self.client, which, audit))
        }

        pub fn power_state(&mut self, uri: &str, audit: Audit<'_>) -> Result<PowerState, String> {
            self.rt.block_on(super::power_state(&mut self.client, uri, audit))
        }

        pub fn reset(&mut self, sys: &System, kind: ResetType, dry_run: bool, audit: Audit<'_>) -> Result<(), String> {
            self.rt.block_on(super::reset(&mut self.client, sys, kind, dry_run, audit))
        }

        pub fn power_off(&mut self, which: Which<'_>, how: &PowerOff, audit: Audit<'_>) -> Result<Proof, String> {
            self.rt.block_on(super::power_off(&mut self.client, which, how, audit))
        }
    }

    /// The fingerprint of the certificate the service at `endpoint`
    /// presents ([`crate::pin::presented`]): nothing is sent, nothing is
    /// trusted.
    pub fn presented_fingerprint(endpoint: &str, timeout: Duration) -> Result<Fingerprint, String> {
        let base = base_url(endpoint)?;
        runtime()?.block_on(crate::pin::presented(&base, timeout))
    }
}
