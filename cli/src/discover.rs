//! `discover provider --id <provider>`: DISCOVER WHAT A PROVIDER ADDED BY
//! HAND HOLDS (`aoex prvd add provider` wrote
//! `$AO_HOME/prvd/providers/<id>/provider.yaml`: its endpoint and the
//! reference of its credentials).
//!
//! * A PRODUCT AO KNOWS — family disc contributes a discoverer for it (a
//!   contribution to `disc.fabric`, `disc.discoverer` or `disc.step` of the
//!   product's provider) → that discoverer runs against the endpoint with
//!   the credentials reference: `aoex disc discover --kind … --product …
//!   --source <endpoint> --credentials <reference>`. disc resolves the
//!   reference and writes the assets where every discovery writes them (its
//!   stores); prvd keeps the answer of the last run.
//! * AN UNKNOWN PRODUCT → [`identify_unknown`]: what answers at the
//!   endpoint. Family disc identifies an address (`aoex disc identify
//!   address`: a server, a storage system, a switch …, its vendor and
//!   product); a disc without that command leaves the reach check (a TCP
//!   connection). An identified product disc has a discoverer for is named
//!   as the next step: `discover provider --id <id> --product <product>`.
//!
//! A secret is never read here and never printed: the credentials are a
//! reference, checked (it can be read) and handed on as the reference.
//! Exit codes: 0 discovered, identified, or reachable with no discoverer;
//! 1 not reachable, or the discoverer failed; 2 usage (no endpoint
//! recorded, the credentials no reference); 3 no such provider; 4 refused —
//! the discoverer needs a config that is not written yet.

use fndn_prim::call::{Call, Exit, Outcome};
use std::time::Duration;
use super::*;
use prvd_lifecycle as lc;
use prvd_manifest::{Instance, Source};

/// The extension points of family disc a discoverer is contributed to.
const DISC_POINTS: &[&str] = &["disc.fabric", "disc.step", "disc.discoverer"];

/// What is discovered: the provider as it was added by hand.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Subject {
    pub id: String,
    pub title: Option<String>,
    pub vendor: Option<String>,
    pub class: Option<String>,
    /// the catalogue's product it is an installation of, when the record
    /// (or the call's `--product`) names it
    pub product: Option<String>,
    pub endpoint: Option<String>,
    pub credentials: Option<String>,
    /// added by hand (a shared drop-in) — or a catalogue provider's instance
    pub by_hand: bool,
}

/// A discoverer of family disc and how `aoex disc discover` selects it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Discoverer {
    /// the catalogue's provider (the product) it discovers
    pub provider: String,
    pub point: String,
    /// the contribution's name: a fabric id, a registry coordinate, a step
    pub name: String,
    /// `--kind` and `--product` of `aoex disc discover`
    pub kind: String,
    pub product: String,
    /// the per-product config the kind reads (`toml` · `json`); None = the
    /// endpoint and the reference are all it needs
    pub config: Option<&'static str>,
}

impl Discoverer {
    fn to_value(&self) -> Value {
        json!({ "provider": self.provider, "point": self.point, "name": self.name, "kind": self.kind, "product": self.product, "config": self.config })
    }
}

fn point_id(point: &str) -> &str {
    point.split('@').next().unwrap_or(point)
}

/// `--kind`, `--product` and the config a contribution needs — None: no
/// call of `aoex disc discover` runs it against an endpoint alone.
pub(crate) fn step_of(point: &str, name: &str) -> Option<(String, String, Option<&'static str>)> {
    let s = |a: &str, b: &str, c| Some((a.to_string(), b.to_string(), c));
    match point_id(point) {
        // a fabric id `<family>-<product>`: the storage arrays read their
        // endpoint and reference from the call, the driver fabrics a TOML
        "disc.fabric" => match name.split_once('-')? {
            ("stor", p) => s("storage", p, None),
            (k @ ("db" | "virt" | "ctr" | "wf"), p) => s(k, p, Some("toml")),
            _ => None,
        },
        // a registry coordinate: the discoverer's own JSON config
        "disc.discoverer" => s("registry", name, Some("json")),
        // a step `<kind> <product>` whose source is one endpoint
        "disc.step" => match name.split_once(' ')? {
            ("cloud", p @ ("k8s" | "azure" | "gcp")) => s("cloud", p, None),
            ("bmc", "redfish") => s("bmc", "redfish", None),
            ("facility", p @ ("bacnet" | "modbus")) => s("facility", p, None),
            ("network", "snmp") => s("network", "snmp", None),
            ("fabric", "nvme-of") => s("fabric", "nvme-of", None),
            _ => None,
        },
        _ => None,
    }
}

fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect()
}

/// THE PRODUCT AO KNOWS: the catalogue's provider the subject is — by its
/// id, by the product its record names, or by its title (the same vendor
/// and class where both say one) — and the discoverer family disc
/// contributes for it. One that needs no config before one that does.
pub(crate) fn known_discoverer(cat: &Catalogue, sub: &Subject) -> Option<Discoverer> {
    let of = |provider: &str| -> Option<Discoverer> {
        let mut found: Vec<Discoverer> = cat
            .parts
            .iter()
            .filter(|l| l.part.provider == provider && l.family == "disc" && l.source == Source::Family)
            .flat_map(|l| l.part.contributes.iter())
            .filter(|c| DISC_POINTS.contains(&point_id(&c.point)))
            .filter_map(|c| {
                let (kind, product, config) = step_of(&c.point, &c.name)?;
                Some(Discoverer { provider: provider.to_string(), point: point_id(&c.point).to_string(), name: c.name.clone(), kind, product, config })
            })
            .collect();
        found.sort_by_key(|d| (d.config.is_some(), DISC_POINTS.iter().position(|p| *p == d.point)));
        found.into_iter().next()
    };
    if let Some(d) = sub.product.as_deref().and_then(of).or_else(|| of(&sub.id)) {
        return Some(d);
    }
    let title = sub.title.as_deref().map(norm).filter(|t| !t.is_empty())?;
    // a vendor is the same when one name holds the other (NetApp · NetApp, Inc.)
    let same = |a: Option<&str>, b: Option<String>| match (a.map(norm), b.as_deref().map(norm)) {
        (Some(a), Some(b)) if !a.is_empty() && !b.is_empty() => a.contains(&b) || b.contains(&a),
        _ => true,
    };
    let providers = cat.providers();
    let mut hits = providers
        .iter()
        .filter(|(id, p)| **id != sub.id && (norm(id) == title || p.title().is_some_and(|t| norm(&t) == title)))
        .filter(|(_, p)| same(sub.vendor.as_deref(), p.vendor()) && same(sub.class.as_deref(), p.class()))
        .filter_map(|(id, _)| of(id));
    let first = hits.next()?;
    // two products of that title: none is taken for it
    hits.next().is_none().then_some(first)
}

/// The discoverer for a product as disc's identification names it (its
/// words, not an id): the product alone, then with its vendor before it
/// (`ONTAP` of `NetApp` is the catalogue's `NetApp ONTAP`).
pub(crate) fn discoverer_for_identified(cat: &Catalogue, vendor: Option<&str>, product: &str) -> Option<Discoverer> {
    let kebab = |s: &str| s.to_ascii_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-");
    let mut names = vec![product.to_string()];
    if let Some(v) = vendor.filter(|v| !norm(product).starts_with(&norm(v))) {
        names.push(format!("{v} {product}"));
    }
    names.into_iter().find_map(|n| known_discoverer(cat, &Subject { product: Some(kebab(&n)), title: Some(n), vendor: vendor.map(str::to_string), ..Subject::default() }))
}

/// What answers at an endpoint whose product AO has no discoverer for.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Verdict {
    pub reachable: bool,
    /// family disc identified it (`aoex disc identify address`) — false:
    /// only the reach check ran
    pub identified: bool,
    /// server · storage · switch · file-server · management-board · unknown
    pub kind: Option<String>,
    pub vendor: Option<String>,
    pub product: Option<String>,
    pub version: Option<String>,
    /// as disc says it (a number or a word)
    pub confidence: Option<Value>,
    /// what the identification rests on, line by line
    pub evidence: Vec<String>,
    /// what a server holds (databases, VMs, containers) — disc fills it
    pub components: Vec<Value>,
    /// reachable: how it was reached; not reachable: why
    pub detail: String,
}

impl Verdict {
    /// `kind · vendor · product version` — what it is, in one line.
    pub fn line(&self) -> String {
        let product = [self.product.as_deref(), self.version.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(" ");
        [self.kind.as_deref(), self.vendor.as_deref(), Some(product.as_str())].into_iter().flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
    }
    /// the kind says what it is (not `unknown`)
    pub fn named(&self) -> bool {
        self.identified && self.kind.as_deref().is_some_and(|k| k != "unknown")
    }
}

/// THE UNKNOWN PRODUCT'S ONE STEP: what is at the endpoint? Family disc
/// identifies the address when it has the command; else — and when its
/// answer cannot be read — the endpoint is only reached (a TCP connection,
/// 5 s). The callers read the verdict alone.
pub(crate) fn identify_unknown(home: &Path, endpoint: &str, reference: Option<&str>) -> Verdict {
    if let Some(v) = disc_identify(home, endpoint, reference) {
        return v;
    }
    match reach(endpoint) {
        Ok(at) => Verdict { reachable: true, detail: format!("{at} accepts a connection"), ..Verdict::default() },
        Err(why) => Verdict { reachable: false, detail: why, ..Verdict::default() },
    }
}

/// The address `identify` is asked about: the endpoint's host.
pub(crate) fn address_of(endpoint: &str) -> Option<String> {
    if let Some((h, _)) = deliver::host_port(endpoint) {
        return Some(h);
    }
    let rest = endpoint.split_once("://").map_or(endpoint, |(_, r)| r);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host).trim();
    (!host.is_empty() && !host.contains(char::is_whitespace)).then(|| host.to_string())
}

/// `aoex disc identify address --address <host> [--credentials REF]
/// --output json` — None: this disc has no such command, or its answer is
/// no verdict.
fn disc_identify(home: &Path, endpoint: &str, reference: Option<&str>) -> Option<Verdict> {
    let prog = disc_program().ok()?;
    let address = address_of(endpoint)?;
    if !disc_call(&prog, home).args(["identify", "--help"]).timeout(IDENTIFY_LIMIT).run().success() {
        return None;
    }
    let mut c = disc_call(&prog, home).args(["identify", "address", "--address", &address]);
    if let Some(r) = reference {
        c = c.args(["--credentials", r]);
    }
    let c = c.args(["--output", "json"]).env_remove("AO_OUTPUT").env_remove("AO_MODE");
    let o = ended(c, "disc's identify", IDENTIFY_LIMIT).ok()?;
    let v: Value = serde_json::from_str(o.stdout_text().trim()).ok()?;
    verdict_of(&v, o.success(), &address)
}

/// The longest one question to disc may take: a discoverer of a large
/// estate is slow, one that hangs must not hold the caller for ever.
const IDENTIFY_LIMIT: Duration = Duration::from_secs(300);
const DISCOVER_LIMIT: Duration = Duration::from_secs(4 * 3600);
/// What is kept of a discoverer's answer.
const ANSWER_MAX: usize = 256 << 20;

fn disc_call(prog: &[String], home: &Path) -> Call {
    Call::program(&prog[0]).args(&prog[1..]).env("AO_HOME", home).capture(ANSWER_MAX)
}

/// The call's end, or why there is none: past `limit` it is stopped with
/// everything it started.
fn ended(c: Call, what: &str, limit: Duration) -> Result<Exit, String> {
    match c.timeout(limit).run() {
        Outcome::Exited(e) if e.stdout_truncated => Err(format!("{what} answered more than {} MiB", ANSWER_MAX >> 20)),
        Outcome::Exited(e) => Ok(e),
        Outcome::TimedOut { stderr_tail, .. } => {
            let last = String::from_utf8_lossy(&stderr_tail);
            Err(format!("{what} gave no answer within {} seconds and was stopped{}", limit.as_secs(), if last.trim().is_empty() { String::new() } else { format!(": {}", tail(&last, 5)) }))
        }
        Outcome::Absent(m) | Outcome::Failed(m) => Err(m),
    }
}

/// disc's answer as a verdict: kind, vendor, product, version, confidence,
/// evidence, components; `reachable` when it says so, else its exit code.
pub(crate) fn verdict_of(v: &Value, ok: bool, address: &str) -> Option<Verdict> {
    let o = v.as_object()?;
    let s = |k: &str| o.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let reachable = o.get("reachable").and_then(Value::as_bool).unwrap_or(ok);
    let evidence: Vec<String> = match o.get("evidence") {
        Some(Value::Array(a)) => a.iter().map(|e| e.as_str().map_or_else(|| e.to_string(), str::to_string)).collect(),
        Some(Value::String(t)) => t.lines().map(str::to_string).collect(),
        _ => Vec::new(),
    };
    let kind = s("kind");
    if kind.is_none() && o.get("reachable").is_none() {
        return None;
    }
    let detail = if reachable { format!("{address} was identified by disc") } else { s("reason").or_else(|| s("message")).or_else(|| s("error")).or_else(|| evidence.first().cloned()).unwrap_or_else(|| format!("{address} did not answer")) };
    Some(Verdict {
        reachable,
        identified: true,
        kind,
        vendor: s("vendor"),
        product: s("product"),
        version: s("version"),
        confidence: o.get("confidence").filter(|c| !c.is_null()).cloned(),
        evidence,
        components: o.get("components").and_then(Value::as_array).cloned().unwrap_or_default(),
        detail,
    })
}

/// Does the endpoint accept a TCP connection now (5 s)? The address reached.
fn reach(endpoint: &str) -> Result<String, String> {
    use std::net::ToSocketAddrs;
    let Some((h, p)) = deliver::host_port(endpoint) else {
        return Err(format!("endpoint `{endpoint}` names no host and port"));
    };
    let addrs = (h.as_str(), p).to_socket_addrs().map_err(|e| format!("{h}:{p}: {e}"))?;
    let mut last = format!("{h}:{p}: no address");
    for a in addrs {
        match std::net::TcpStream::connect_timeout(&a, std::time::Duration::from_secs(5)) {
            Ok(_) => return Ok(format!("{h}:{p}")),
            Err(e) => last = format!("{h}:{p}: {e}"),
        }
    }
    Err(last)
}

/// The reference schemes a discovery takes: the fleet's (`env:` · `file:` ·
/// `vault:` · `credential:` · `safe://`), the secret stores' and disc's
/// keyring and ambient ones. `basic:` holds the secret itself: refused.
const REFERENCE_SCHEMES: &[&str] = &["env", "file", "vault", "credential", "safe", "keyfile", "vault-kv", "keyring", "ambient"];

/// The credentials as a reference — never echoed when they are none (what
/// was written may be the secret).
pub(crate) fn reference_of(credentials: &str) -> Result<String, Fail> {
    let c = credentials.trim();
    let ok = c.split_once(':').is_some_and(|(scheme, rest)| REFERENCE_SCHEMES.contains(&scheme) && !rest.trim_start_matches('/').is_empty());
    if ok {
        Ok(c.to_string())
    } else {
        Err(usage("the provider's credentials are no reference (env:NAME · file:/path · vault:<connection>/<path>#<field> · credential:<name> · keyring:<service>/<user>) — a secret is never recorded; write the reference with `aoex prvd add provider --credentials`"))
    }
}

/// Can the reference be read? Only the forms prvd reads itself are tried
/// (env · file · vault); the value is dropped unread.
fn check_reference(cli: &Cli, reference: &str) -> Result<(), String> {
    match prvd_conn::Reference::parse(reference) {
        Ok(r) => read_reference(cli, &r).map(drop).map_err(|f| format!("credentials {}: {}", r.target(), f.message)),
        Err(_) => Ok(()),
    }
}

fn text(v: &serde_yaml::Value, key: &str) -> Option<String> {
    v.get(key).and_then(|x| x.as_str()).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

/// The provider's record: the shared drop-in `add provider` wrote
/// (`prvd/providers/<id>/provider.yaml`: endpoint, credentials) and, for
/// what it does not say, the estate's instance
/// (`config/providers/<id>/instance.yaml`).
pub(crate) fn subject(home: &Path, cat: &Catalogue, id: &str) -> Result<Subject, Fail> {
    if !prvd_manifest::is_kebab(id) {
        return Err(usage(format!("`{id}` is not a provider id (lowercase words joined by `-`)")));
    }
    let mut sub = Subject { id: id.to_string(), ..Subject::default() };
    let file = home.join("prvd").join("providers").join(id).join("provider.yaml");
    if file.is_file() {
        let t = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let y: serde_yaml::Value = serde_yaml::from_str(&t).map_err(|e| format!("{}: {e}", file.display()))?;
        sub.by_hand = true;
        sub.title = text(&y, "title");
        sub.vendor = text(&y, "vendor");
        sub.class = text(&y, "class");
        sub.product = text(&y, "product");
        sub.endpoint = text(&y, "endpoint");
        sub.credentials = text(&y, "credentials");
    } else {
        let Some(p) = cat.providers().remove(id) else {
            return Err(not_found(format!("no provider `{id}` (aoex prvd list; `aoex prvd add provider --id {id} …` adds one)")));
        };
        (sub.title, sub.vendor, sub.class) = (p.title(), p.vendor(), p.class());
    }
    if let Some((i, _, _)) = Instance::find(home, None, id).map_err(Fail::from)? {
        sub.endpoint = sub.endpoint.or(i.endpoint.filter(|e| !e.trim().is_empty()));
        sub.credentials = sub.credentials.or(i.credentials.filter(|c| !c.trim().is_empty()));
    }
    Ok(sub)
}

/// The config a discoverer reads beside the endpoint — the operator's file
/// in the provider's customization directory.
pub(crate) fn config_file(home: &Path, id: &str, ext: &str) -> PathBuf {
    Instance::dir(home, prvd_manifest::InstanceScope::Estate, None, id).join(format!("discover.{ext}"))
}

/// The words of `aoex disc discover` for one provider.
pub(crate) fn disc_args(d: &Discoverer, endpoint: &str, reference: Option<&str>, config: Option<&Path>) -> Vec<String> {
    let mut v: Vec<String> = ["discover", "--kind", &d.kind, "--product", &d.product, "--source", endpoint].iter().map(|s| s.to_string()).collect();
    if let Some(r) = reference {
        v.extend(["--credentials".to_string(), r.to_string()]);
    }
    if let Some(c) = config {
        v.extend(["--config".to_string(), c.display().to_string()]);
    }
    v
}

/// The program that discovers: `aoex disc` (aoex on PATH), else `aoex-disc`
/// beside this binary or on PATH. `AO_PRVD_DISC` names another program (its
/// leading words split on spaces).
fn disc_program() -> Result<Vec<String>, Fail> {
    if let Ok(p) = std::env::var("AO_PRVD_DISC") {
        let v: Vec<String> = p.split_whitespace().map(str::to_string).collect();
        if !v.is_empty() {
            return Ok(v);
        }
    }
    let on_path = |prog: &str| std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(prog)).find(|f| f.is_file()));
    if let Some(a) = on_path("aoex") {
        return Ok(vec![a.display().to_string(), "disc".into()]);
    }
    let beside = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("aoex-disc"))).filter(|f| f.is_file());
    if let Some(b) = beside.or_else(|| on_path("aoex-disc")) {
        return Ok(vec![b.display().to_string()]);
    }
    Err(Fail { code: 1, error: "no-disc", message: "family disc discovers, and neither `aoex` nor `aoex-disc` is on PATH — install family disc".into() })
}

fn actor() -> String {
    ["AO_ACCOUNT", "AO_USER", "USER", "LOGNAME"].iter().filter_map(|k| std::env::var(k).ok()).find(|v| !v.is_empty()).unwrap_or_else(|| "unknown".into())
}

/// The last answer per provider (`$AO_DATA/state/prvd/discover/<id>.json`)
/// and one line per run in the trail beside it (`discover.jsonl`).
fn record(answer: &Value, id: &str) {
    let dir = lc::data_dir().join("state").join("prvd");
    if let Err(e) = std::fs::create_dir_all(dir.join("discover")) {
        eprintln!("warning: {}: {e} — the answer is not kept", dir.display());
        return;
    }
    if let Ok(t) = serde_json::to_string_pretty(answer) {
        let tmp = dir.join("discover").join(format!(".{id}.{}", std::process::id()));
        let to = dir.join("discover").join(format!("{id}.json"));
        if let Err(e) = std::fs::write(&tmp, t).and_then(|_| std::fs::rename(&tmp, &to)) {
            eprintln!("warning: {}: {e} — the last answer is not kept", to.display());
        }
    }
    let line = json!({ "at": answer["at"], "by": answer["by"], "provider": id, "state": answer["state"], "message": answer["message"] });
    crate::deliver::append(&dir.join("discover.jsonl"), &line);
}

/// The last lines of what a program said, for the answer.
fn tail(s: &str, lines: usize) -> String {
    let v: Vec<&str> = s.lines().map(str::trim_end).filter(|l| !l.is_empty()).collect();
    v[v.len().saturating_sub(lines)..].join("\n")
}

/// `discover provider --id <id> [--product <product>] [--dry-run]`
pub(crate) fn discover(cli: &Cli, id: &str, product: Option<&str>, dry_run: bool, json: bool) -> Result<(), Fail> {
    let home = match cli.home.as_deref().filter(|h| !h.as_os_str().is_empty()) {
        Some(h) if h.is_dir() => h,
        Some(h) => return Err(usage(format!("AO_HOME {}: not a directory", h.display()))),
        None => return Err(usage("a provider added by hand is an installation's: --home / AO_HOME")),
    };
    let cat = prvd_manifest::installed(home);
    let mut sub = subject(home, &cat, id)?;
    if let Some(p) = product.map(str::trim).filter(|p| !p.is_empty()) {
        sub.product = Some(p.to_string());
    }
    let Some(endpoint) = sub.endpoint.clone() else {
        return Err(usage(format!("{id}: no endpoint is recorded — nothing to discover (`aoex prvd add provider --id {id} --endpoint …`)")));
    };
    let reference = sub.credentials.as_deref().map(reference_of).transpose()?;
    let known = known_discoverer(&cat, &sub);
    if let (None, Some(p)) = (&known, product.map(str::trim).filter(|p| !p.is_empty())) {
        return Err(not_found(format!("--product {p}: family disc has no discoverer for it that an endpoint alone runs (aoex prvd list --point 'disc.*')")));
    }
    let config = known.as_ref().and_then(|d| d.config.map(|ext| config_file(home, id, ext)));
    let call = known.as_ref().map(|d| disc_args(d, &endpoint, reference.as_deref(), config.as_deref()));

    let mut answer = json!({
        "provider": id,
        "endpoint": endpoint,
        "credentials": reference,
        "known": known.is_some(),
        "discoverer": known.as_ref().map(Discoverer::to_value),
        "at": lc::iso(lc::now()),
        "by": actor(),
    });
    // (state, message, exit code)
    let (state, message, code): (&str, String, u8) = if dry_run {
        let m = match (&known, &call) {
            (Some(d), Some(c)) => {
                answer["call"] = json!(c);
                let need = config.as_ref().filter(|f| !f.is_file()).map(|f| format!(" — its config {} is not written yet", f.display())).unwrap_or_default();
                format!("would discover with disc's {} ({}): aoex disc {}{need}; nothing reached, nothing stored", d.name, d.provider, c.join(" "))
            }
            _ => format!("no discovery for this product yet: would identify what answers at {endpoint}; nothing reached, nothing stored"),
        };
        ("planned", m, 0)
    } else if let (Some(d), Some(c)) = (&known, &call) {
        run_known(cli, home, d, c, &endpoint, reference.as_deref(), config.as_deref(), &mut answer)
    } else {
        let v = identify_unknown(home, &endpoint, reference.as_deref());
        // an identified product disc has a discoverer for: the next step
        let next = v.product.as_deref().filter(|_| v.reachable).and_then(|p| discoverer_for_identified(&cat, v.vendor.as_deref(), p));
        answer["identified"] = json!(v.identified);
        answer["identity"] = json!({ "kind": v.kind, "vendor": v.vendor, "product": v.product, "version": v.version, "confidence": v.confidence, "evidence": v.evidence, "components": v.components });
        answer["detail"] = json!(v.detail);
        answer["next"] = json!(next.as_ref().map(|d| json!({ "op": "discover", "product": d.provider, "discoverer": d.to_value(), "command": format!("aoex prvd discover provider --id {id} --product {}", d.provider) })));
        if !v.reachable {
            ("unreachable", format!("not reachable: {}", v.detail), 1)
        } else if v.named() {
            let conf = v.confidence.as_ref().map(|c| format!(" (confidence {})", c.as_str().map_or_else(|| c.to_string(), str::to_string))).unwrap_or_default();
            let then = next.as_ref().map(|d| format!("; disc has a discoverer for it ({}): discover provider --id {id} --product {}", d.name, d.provider)).unwrap_or_else(|| "; no discovery for this product yet".to_string());
            ("identified", format!("identified: {}{conf}{then}", v.line()), 0)
        } else {
            ("reachable", "reachable, no discovery for this product yet".to_string(), 0)
        }
    };
    answer["state"] = json!(state);
    answer["message"] = json!(message);
    if !dry_run {
        record(&answer, id);
    }
    if json {
        emit(&answer)?;
    } else if dry_run {
        println!("DRY RUN — {id}: {message}");
    } else {
        println!("{id}: {message}");
    }
    match code {
        0 => Ok(()),
        4 => Err(Fail { code, error: "refused", message: format!("{id}: {message}") }),
        _ => Err(Fail { code, error: if state == "unreachable" { "unreachable" } else { "failed" }, message: format!("{id}: {message}") }),
    }
}

/// The known product: the reference checked, the endpoint reached, the
/// discoverer run — (state, message, exit code).
#[allow(clippy::too_many_arguments)]
fn run_known(cli: &Cli, home: &Path, d: &Discoverer, call: &[String], endpoint: &str, reference: Option<&str>, config: Option<&Path>, answer: &mut Value) -> (&'static str, String, u8) {
    if let Some(f) = config.filter(|f| !f.is_file()) {
        return ("needs-config", format!("disc has a discoverer for this product ({}), and it reads its own config: write {} (the endpoint and the credentials by reference, as `aoex disc discover --help` says), then discover again", d.name, f.display()), 4);
    }
    if let Some(Err(e)) = reference.map(|r| check_reference(cli, r)) {
        return ("failed", e, 1);
    }
    // an endpoint that names a host and port is reached first: the answer
    // is then the address's, not a discoverer's time-out
    if deliver::host_port(endpoint).is_some() {
        if let Err(why) = reach(endpoint) {
            return ("unreachable", format!("not reachable: {why}"), 1);
        }
    }
    let prog = match disc_program() {
        Ok(p) => p,
        Err(f) => return ("failed", f.message, 1),
    };
    let o = match ended(disc_call(&prog, home).args(call), &format!("disc's {}", d.name), DISCOVER_LIMIT) {
        Ok(o) => o,
        Err(e) => return ("failed", e, 1),
    };
    let (out, err) = (o.stdout_text(), o.stderr_text());
    answer["call"] = json!(call);
    answer["result"] = serde_json::from_str::<Value>(out.trim()).unwrap_or_else(|_| json!(tail(&out, 20)));
    if o.success() {
        ("discovered", format!("discovered with disc's {} ({})", d.name, d.provider), 0)
    } else {
        let why = tail(if err.trim().is_empty() { &out } else { &err }, 5);
        ("failed", format!("disc's {} failed (exit {}): {why}", d.name, o.code().unwrap_or(1)), 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A discoverer that hangs is stopped with its children, and said.
    #[test]
    fn a_program_that_does_not_end_is_stopped() {
        let t = std::time::Instant::now();
        let e = ended(Call::program("/bin/sh").args(["-c", "echo reading the array >&2; sleep 600 & wait"]), "disc's stor-x", Duration::from_secs(1)).unwrap_err();
        assert!(e.contains("disc's stor-x gave no answer within 1 seconds and was stopped: reading the array"), "{e}");
        assert!(t.elapsed() < Duration::from_secs(60));
        assert_eq!(ended(Call::program("/bin/sh").args(["-c", "echo x; exit 3"]), "it", Duration::from_secs(60)).unwrap().code(), Some(3));
    }

    // tests: discover provider
    fn write(p: &Path, t: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, t).unwrap();
    }

    fn disc_part(provider: &str, title: &str, vendor: &str, class: &str, contributes: &str) -> String {
        format!("provider: {provider}\ntitle: {title}\nvendor: {vendor}\nwhat: W\nclass: {class}\nversion: 0.1.0\nstate: partial\nlicence: Proprietary\ncontributes:\n{contributes}")
    }

    fn home() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let h = d.path();
        write(&h.join("disc/specs/extension-points.yaml"), "family: disc\npoints:\n  - {id: disc.fabric, contract: 1, what: a fabric, external: false}\n  - {id: disc.discoverer, contract: 1, what: a discoverer, external: false}\n");
        write(&h.join("disc/specs/providers/netapp-ontap.yaml"), &disc_part("netapp-ontap", "NetApp ONTAP", "NetApp", "storage", "  - {point: disc.fabric@1, name: stor-ontap, load: builtin, crate: x}\n"));
        write(
            &h.join("disc/specs/providers/postgresql.yaml"),
            &disc_part("postgresql", "PostgreSQL", "PGDG", "database", "  - {point: disc.discoverer@1, name: db/pg, load: builtin, crate: x}\n  - {point: disc.fabric@1, name: db-pg, load: builtin, crate: x}\n"),
        );
        d
    }

    fn by_hand(h: &Path, id: &str, more: &str) {
        write(&h.join("prvd/providers").join(id).join("provider.yaml"), &format!("provider: {id}\nversion: 0.1.0\nstate: planned\nlicence: Proprietary\ncontributes: []\n{more}"));
    }

    #[test]
    fn a_contribution_is_a_call_of_disc_discover_or_none() {
        let s = |a: &str, b: &str, c| Some((a.to_string(), b.to_string(), c));
        assert_eq!(step_of("disc.fabric@1", "stor-pure-fa"), s("storage", "pure-fa", None));
        assert_eq!(step_of("disc.fabric", "db-pg"), s("db", "pg", Some("toml")));
        assert_eq!(step_of("disc.discoverer@1", "prot/acronis"), s("registry", "prot/acronis", Some("json")));
        assert_eq!(step_of("disc.step@1", "bmc redfish"), s("bmc", "redfish", None));
        // no endpoint alone runs these
        assert_eq!(step_of("disc.step@1", "cloud aws"), None);
        assert_eq!(step_of("disc.fabric@1", "saas-m365"), None);
        assert_eq!(step_of("moni.probe@1", "netapp-ontap"), None);
    }

    #[test]
    fn the_known_product_is_found_by_id_product_or_title() {
        // tests: discover provider
        let d = home();
        let h = d.path();
        by_hand(h, "filer-lab", "title: NetApp ONTAP\nvendor: NetApp\nclass: storage\nendpoint: https://127.0.0.1:1\ncredentials: env:FILER\n");
        by_hand(h, "pg-prod", "title: The production database\nproduct: postgresql\nendpoint: 127.0.0.1:5432\n");
        by_hand(h, "acme-box", "title: Acme Box\nvendor: Acme\nclass: storage\nendpoint: 127.0.0.1:9\n");
        by_hand(h, "ontap-of-another", "title: NetApp ONTAP\nvendor: Somebody Else\nclass: storage\nendpoint: 127.0.0.1:9\n");
        let cat = prvd_manifest::installed(h);
        let sub = subject(h, &cat, "filer-lab").unwrap();
        assert!(sub.by_hand && sub.endpoint.as_deref() == Some("https://127.0.0.1:1") && sub.credentials.as_deref() == Some("env:FILER"));
        let k = known_discoverer(&cat, &sub).unwrap();
        assert_eq!((k.provider.as_str(), k.kind.as_str(), k.product.as_str(), k.config), ("netapp-ontap", "storage", "ontap", None));
        assert_eq!(disc_args(&k, "https://f", Some("env:FILER"), None).join(" "), "discover --kind storage --product ontap --source https://f --credentials env:FILER");
        // by the product its record names; the fabric (a TOML) before the registry — both need a config
        let k = known_discoverer(&cat, &subject(h, &cat, "pg-prod").unwrap()).unwrap();
        assert_eq!((k.provider.as_str(), k.kind.as_str(), k.config), ("postgresql", "db", Some("toml")));
        // the catalogue's own id
        let k = known_discoverer(&cat, &subject(h, &cat, "netapp-ontap").unwrap()).unwrap();
        assert_eq!(k.name, "stor-ontap");
        // unknown: no product of that title; another vendor's is not it
        assert_eq!(known_discoverer(&cat, &subject(h, &cat, "acme-box").unwrap()), None);
        assert_eq!(known_discoverer(&cat, &subject(h, &cat, "ontap-of-another").unwrap()), None);
        assert_eq!(subject(h, &cat, "nope").err().map(|f| f.code), Some(3));
        // what disc identified (its words, not an id) finds the product too
        assert_eq!(discoverer_for_identified(&cat, Some("NetApp, Inc."), "NetApp ONTAP").map(|d| d.provider), Some("netapp-ontap".to_string()));
        assert_eq!(discoverer_for_identified(&cat, Some("NetApp"), "ONTAP").map(|d| d.provider), Some("netapp-ontap".to_string()));
        assert_eq!(discoverer_for_identified(&cat, None, "postgresql").map(|d| d.provider), Some("postgresql".to_string()));
        assert_eq!(discoverer_for_identified(&cat, Some("Acme"), "ONTAP"), None);
    }

    #[test]
    fn the_instance_says_what_the_record_does_not() {
        let d = home();
        let h = d.path();
        by_hand(h, "acme-box", "title: Acme Box\n");
        write(&h.join("config/providers/acme-box/instance.yaml"), "provider: acme-box\nform: external\nendpoint: 10.0.0.9:443\ncredentials: file:/run/s/acme\n");
        let cat = prvd_manifest::installed(h);
        let sub = subject(h, &cat, "acme-box").unwrap();
        assert_eq!((sub.endpoint.as_deref(), sub.credentials.as_deref()), (Some("10.0.0.9:443"), Some("file:/run/s/acme")));
    }

    #[test]
    fn credentials_are_a_reference_and_a_secret_is_never_echoed() {
        for r in ["env:FILER", "file:/run/s/x", "vault:dev/app#password", "credential:filer", "keyring://filer/admin", "safe://x/y", "ambient://kubeconfig"] {
            assert_eq!(reference_of(r).ok().as_deref(), Some(r));
        }
        for bad in ["hunter2", "basic://admin:hunter2", "env:", "admin:hunter2"] {
            let f = reference_of(bad).err().unwrap();
            assert_eq!(f.code, 2);
            assert!(!f.message.contains("hunter2"), "{}", f.message);
        }
    }

    #[test]
    fn the_address_asked_about_is_the_endpoints_host() {
        assert_eq!(address_of("https://filer.lab:8443/api").as_deref(), Some("filer.lab"));
        assert_eq!(address_of("10.0.0.9").as_deref(), Some("10.0.0.9"));
        assert_eq!(address_of("ssh://admin@sw1").as_deref(), Some("sw1"));
        assert_eq!(address_of(""), None);
    }

    #[test]
    fn discs_answer_is_the_verdict() {
        // tests: discover provider
        let v = verdict_of(&json!({"kind": "storage", "vendor": "NetApp", "product": "ONTAP", "version": "9.14", "confidence": 0.9, "evidence": ["443: ONTAP REST", "22: ssh"], "components": []}), true, "10.0.0.9").unwrap();
        assert!(v.reachable && v.named() && v.evidence.len() == 2);
        assert_eq!(v.line(), "storage · NetApp · ONTAP 9.14");
        let v = verdict_of(&json!({"kind": "unknown", "confidence": "low", "evidence": []}), true, "h").unwrap();
        assert!(v.reachable && !v.named());
        let v = verdict_of(&json!({"reachable": false, "reason": "no port answers"}), false, "h").unwrap();
        assert!(!v.reachable && v.detail == "no port answers");
        // no verdict: the reach check answers instead
        assert_eq!(verdict_of(&json!({"error": "usage"}), false, "h"), None);
        assert_eq!(verdict_of(&json!("text"), true, "h"), None);
    }

    #[test]
    fn the_unknown_product_is_reached_or_not_when_disc_does_not_identify() {
        // tests: discover provider
        let d = tempfile::tempdir().unwrap();
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        // no AO_PRVD_DISC here and `false` has no identify: the fallback
        std::env::set_var("AO_PRVD_DISC", "false");
        let v = identify_unknown(d.path(), &format!("https://127.0.0.1:{port}/api"), None);
        assert!(v.reachable && !v.identified && v.detail.contains(&port.to_string()), "{v:?}");
        drop(l);
        let v = identify_unknown(d.path(), &format!("127.0.0.1:{port}"), None);
        assert!(!v.reachable && v.detail.contains("refused"), "{v:?}");
        assert!(!identify_unknown(d.path(), "no-port-here", None).reachable);
    }
}
