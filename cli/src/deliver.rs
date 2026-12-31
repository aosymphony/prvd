//! THE DELIVERY (provider-concept §2.1f, user 2026-11-26: "the providers
//! can be provided as containers, VMs or as an API to an external system"):
//! the form an estate USES per provider — its instance.
//!
//! - `list instances` · `show instance` — the instance files
//!   (`$AO_HOME/config/[<family>/]providers/<p>/instance.yaml`) joined with
//!   what each provider offers (its parts' `delivery:`);
//! - `set instance` — record the form by hand (a system someone else runs);
//! - `provision` · `deprovision` — AO runs it: the family's recipe is
//!   executed by sdlc (`aoex sdlc provider install | uninstall`), which
//!   starts the container through vcft or the VM through vvft, checks its
//!   health and keeps the installation record; the instance is written
//!   here. The estate's container on this host's Podman is installed as a
//!   unit (a quadlet): it starts again after a reboot;
//! - `start` · `stop` · `update` — what AO runs for a provider is started,
//!   stopped, or made again with a new pinned image (health-checked; the
//!   image before is put back when the new one is not healthy) — sdlc's
//!   `provider start | stop | update`; the instance's health is kept here;
//! - `connect` — an external system: its connection (a type of
//!   specs/connections, the secret by reference) and its endpoint.
//!
//! The rights are the router's (each verb's card names provider-admin or
//! provider-operator); every change is audited beside the lifecycle's.

use super::*;
use prvd_lifecycle as lc;
use prvd_manifest::instance::is_reference;
use prvd_manifest::{Form, Instance, InstanceHealth, InstanceScope, Stamp};

pub(crate) fn home_of(cli: &Cli) -> Result<&Path, Fail> {
    match cli.home.as_deref().filter(|h| !h.as_os_str().is_empty()) {
        Some(h) if h.is_dir() => Ok(h),
        Some(h) => Err(usage(format!("AO_HOME {}: not a directory", h.display()))),
        None => Err(usage("the instances are an installation's: --home / AO_HOME")),
    }
}

fn actor() -> String {
    for k in ["AO_ACCOUNT", "AO_USER", "USER", "LOGNAME"] {
        if let Ok(v) = std::env::var(k) {
            if !v.is_empty() {
                return v;
            }
        }
    }
    "unknown".into()
}

pub(crate) fn stamp() -> Stamp {
    Stamp { at: lc::iso(lc::now()), by: actor() }
}

/// `--scope`: the estate's instance, or one family's.
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum ScopeArg {
    Estate,
    Family,
}

/// `--form` of provision: what AO runs.
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum RunForm {
    Container,
    Vm,
}

impl RunForm {
    fn form(self) -> Form {
        match self {
            RunForm::Container => Form::Container,
            RunForm::Vm => Form::Vm,
        }
    }
}

/// `--form` of set instance.
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum AnyForm {
    Container,
    Vm,
    External,
}

impl AnyForm {
    fn form(self) -> Form {
        match self {
            AnyForm::Container => Form::Container,
            AnyForm::Vm => Form::Vm,
            AnyForm::External => Form::External,
        }
    }
}

fn scope_of(cli: &Cli, scope: Option<ScopeArg>) -> Result<(InstanceScope, Option<&str>), Fail> {
    match scope.unwrap_or(ScopeArg::Estate) {
        ScopeArg::Estate => Ok((InstanceScope::Estate, None)),
        ScopeArg::Family => match cli.family.as_deref() {
            Some(f) => Ok((InstanceScope::Family, Some(f))),
            None => Err(usage("--scope family: which family's instance? --family <family> (or `aoex prvd <family> …`)")),
        },
    }
}

/// The audit trail of the instances: one JSON line per change, beside the
/// lifecycle's (`$AO_DATA/state/prvd/instances.jsonl`).
pub(crate) fn audit(verb: &str, provider: &str, from: &str, to: &str, detail: &str) {
    let line = json!({ "at": lc::iso(lc::now()), "by": actor(), "verb": verb, "provider": provider, "from": from, "to": to, "detail": detail });
    append(&lc::data_dir().join("state").join("prvd").join("instances.jsonl"), &line);
}

/// One line to a trail. The change it records is done, so the command goes on;
/// that the trail misses it is said.
pub(crate) fn append(trail: &Path, line: &Value) {
    use std::io::Write;
    let write = || -> std::io::Result<()> {
        if let Some(d) = trail.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::OpenOptions::new().create(true).append(true).open(trail)?.write_all(format!("{line}\n").as_bytes())
    };
    if let Err(e) = write() {
        eprintln!("warning: {}: {e} — the change is done, the trail does not have it: {line}", trail.display());
    }
}

fn provider_of<'a>(cat: &'a Catalogue, id: &str) -> Result<prvd_manifest::Provider<'a>, Fail> {
    cat.providers().remove(id).ok_or_else(|| not_found(format!("no provider `{id}` (aoex prvd list)")))
}

fn forms_text(forms: &[Form]) -> String {
    forms.iter().map(|f| f.as_str()).collect::<Vec<_>>().join(" · ")
}

/// One row: the instance (or the default) joined with what the provider offers.
fn row(p: Option<&prvd_manifest::Provider<'_>>, provider: &str, found: Option<(&Instance, InstanceScope, Option<&str>, &Path)>) -> Value {
    let offered: Vec<Form> = p.map(|p| p.delivery()).unwrap_or_else(|| vec![Form::External]);
    let recipes: serde_json::Map<String, Value> = [Form::Container, Form::Vm]
        .into_iter()
        .filter_map(|f| {
            let fams: Vec<Value> = p?.recipes(f).iter().map(|l| json!({ "family": l.family, "recipe": l.part.delivery.get(f).and_then(|d| d.recipe.clone()) })).collect();
            (!fams.is_empty()).then(|| (f.as_str().to_string(), Value::Array(fams)))
        })
        .collect();
    let mut v = json!({
        "provider": provider,
        "title": p.and_then(|p| p.title()),
        "class": p.and_then(|p| p.class()),
        "known": p.is_some(),
        "offered": offered,
        "recipes": recipes,
        "connections": p.map(|p| p.connections()).unwrap_or_default(),
    });
    match found {
        Some((i, scope, family, file)) => {
            v["set"] = json!(true);
            v["scope"] = json!(scope.as_str());
            v["family"] = json!(family);
            v["form"] = json!(i.form);
            v["platform"] = json!(i.platform);
            v["target"] = json!(i.target);
            v["recipe_family"] = json!(i.family);
            v["recipe"] = json!(i.recipe);
            v["endpoint"] = json!(i.endpoint);
            v["connection"] = json!(i.connection);
            v["credentials"] = json!(i.credentials);
            v["health"] = json!(i.health);
            v["provisioned"] = json!(i.provisioned);
            v["images"] = json!(i.images);
            v["previous_image"] = json!(i.previous_image());
            v["changed"] = json!(i.changed);
            v["file"] = json!(file.display().to_string());
            v["offered_form"] = json!(offered.contains(&i.form));
        }
        None => {
            v["set"] = json!(false);
            v["scope"] = json!("estate");
            v["family"] = Value::Null;
            v["form"] = json!(Form::External);
            v["health"] = Value::Null;
        }
    }
    v
}

fn health_word(v: &Value) -> String {
    v["health"]["status"].as_str().unwrap_or("—").to_string()
}

fn print_rows(rows: &[Value]) {
    println!("{:<24} {:<8} {:<10} {:<26} {:<8} {:<34} reached by", "provider", "scope", "form", "offered", "health", "runs on");
    for r in rows {
        let s = |k: &str| r[k].as_str().unwrap_or("").to_string();
        let offered: Vec<&str> = r["offered"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
        let scope = match r["family"].as_str() {
            Some(f) => f.to_string(),
            None => s("scope"),
        };
        let form = if r["set"] == true { s("form") } else { format!("({})", s("form")) };
        let reach = [s("endpoint"), s("connection")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
        println!("{:<24} {:<8} {:<10} {:<26} {:<8} {:<34} {}", s("provider"), scope, form, offered.join(" · "), health_word(r), s("target"), reach);
    }
}

/// `list instances [--all]`
pub(crate) fn list(cli: &Cli, all: bool, json: bool) -> Result<(), Fail> {
    let home = home_of(cli)?;
    let (cat, _) = load(cli)?;
    let provs = cat.providers();
    let mut rows = Vec::new();
    let mut bad = Vec::new();
    let mut seen = BTreeSet::new();
    for (scope, family, file, inst) in Instance::all(home) {
        if let (Some(want), Some(have)) = (cli.family.as_deref(), family.as_deref()) {
            if want != have {
                continue;
            }
        }
        match inst {
            Ok(i) => {
                // one family's view: only the providers it has to do with
                if let Some(f) = cli.family.as_deref() {
                    if family.is_none() && !provs.get(&i.provider).is_some_and(|p| p.families().contains(f) || p.hosts().contains(f)) {
                        continue;
                    }
                }
                seen.insert(i.provider.clone());
                rows.push(row(provs.get(&i.provider), &i.provider, Some((&i, scope, family.as_deref(), &file))));
            }
            Err(e) => bad.push(e),
        }
    }
    if all {
        for (id, p) in &provs {
            if seen.contains(id) {
                continue;
            }
            if let Some(f) = cli.family.as_deref() {
                if !p.families().contains(f) && !p.hosts().contains(f) {
                    continue;
                }
            }
            rows.push(row(Some(p), id, None));
        }
    }
    rows.sort_by(|a, b| (a["provider"].as_str(), a["family"].as_str()).cmp(&(b["provider"].as_str(), b["family"].as_str())));
    if json {
        return emit(&json!({ "instances": rows, "unreadable": bad }));
    }
    if rows.is_empty() {
        println!("no provider instance is recorded — every provider is external (aoex prvd list instances --all true; provision, connect or set instance records one)");
    } else {
        print_rows(&rows);
        if all {
            println!("(form) = no instance recorded: the default, external");
        }
    }
    for b in &bad {
        eprintln!("aoex prvd: {b}");
    }
    Ok(())
}

/// The live health of an instance: a container or VM through sdlc's
/// record and check, an external system through its connection and a TCP
/// connect to its endpoint.
fn probe_instance(cli: &Cli, i: &Instance) -> InstanceHealth {
    let at = lc::iso(lc::now());
    let done = |ok: bool, detail: String| InstanceHealth { status: if ok { "ok" } else { "failed" }.into(), at: at.clone(), detail };
    match i.form {
        Form::Container | Form::Vm => {
            let args = vec!["provider".to_string(), "status".into(), "--provider".into(), i.provider.clone(), "--check".into(), "true".into(), "--output".into(), "json".into()];
            match sdlc(cli, &args) {
                Ok((code, out, err)) => match serde_json::from_str::<Value>(&out) {
                    Ok(v) => {
                        let h = &v["providers"][0]["health"];
                        match h["status"].as_str() {
                            Some(s) => InstanceHealth { status: s.to_string(), at, detail: h["detail"].as_str().unwrap_or("").to_string() },
                            None => done(false, format!("sdlc holds no installation record of {}", i.provider)),
                        }
                    }
                    Err(_) => done(false, format!("aoex sdlc provider status: exit {code}: {}", err.trim())),
                },
                Err(f) => done(false, f.message),
            }
        }
        Form::External => {
            let mut problems = Vec::new();
            if let Some((t, n)) = i.connection.as_deref().and_then(|c| c.split_once('/')) {
                match (resolver(cli), types(cli)) {
                    (Ok(r), Ok(all)) => match all.get(t) {
                        Some(ty) => match r.resolve(ty, n) {
                            Ok(c) => problems.extend(c.secrets.iter().filter_map(|(f, rf)| rf.probe_in(&r).err().map(|e| format!("secret {f}: {e}")))),
                            Err(e) => problems.push(e.to_string()),
                        },
                        None => problems.push(format!("connection type `{t}` is not known")),
                    },
                    _ => problems.push("the connections cannot be read here".into()),
                }
            }
            if let Some(e) = i.endpoint.as_deref() {
                if let Err(m) = reach(e) {
                    problems.push(m);
                }
            }
            done(problems.is_empty(), problems.join("; "))
        }
    }
}

/// host and port of an endpoint (`https://h:8443/x`, `tcp://h:5432`, `h:22`);
/// the scheme's port when none is written
pub(crate) fn host_port(endpoint: &str) -> Option<(String, u16)> {
    let (scheme, rest) = match endpoint.split_once("://") {
        Some((s, r)) => (Some(s), r),
        None => (None, endpoint),
    };
    let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
    let auth = auth.rsplit('@').next().unwrap_or(auth);
    if auth.is_empty() {
        return None;
    }
    let default = match scheme {
        Some("https") | Some("wss") => Some(443),
        Some("http") | Some("ws") => Some(80),
        Some("postgresql") | Some("postgres") => Some(5432),
        Some("ssh") | Some("sftp") => Some(22),
        Some("ldaps") => Some(636),
        Some("ldap") => Some(389),
        _ => None,
    };
    // [v6]:port
    if let Some(r) = auth.strip_prefix('[') {
        let (h, tail) = r.split_once(']')?;
        let port = tail.strip_prefix(':').and_then(|p| p.parse().ok()).or(default)?;
        return Some((h.to_string(), port));
    }
    match auth.rsplit_once(':') {
        Some((h, p)) => p.parse().ok().map(|p| (h.to_string(), p)),
        None => default.map(|p| (auth.to_string(), p)),
    }
}

/// Does the endpoint accept a TCP connection now (5 s)?
fn reach(endpoint: &str) -> Result<(), String> {
    use std::net::ToSocketAddrs;
    let Some((h, p)) = host_port(endpoint) else {
        return Err(format!("endpoint `{endpoint}` names no host and port"));
    };
    let addrs = (h.as_str(), p).to_socket_addrs().map_err(|e| format!("{h}:{p}: {e}"))?;
    let mut last = format!("{h}:{p}: no address");
    for a in addrs {
        match std::net::TcpStream::connect_timeout(&a, std::time::Duration::from_secs(5)) {
            Ok(_) => return Ok(()),
            Err(e) => last = format!("{h}:{p} is not reached: {e}"),
        }
    }
    Err(last)
}

/// `show instance --provider <provider> [--probe true]`
pub(crate) fn show(cli: &Cli, provider: &str, probe: bool, json: bool) -> Result<(), Fail> {
    let home = home_of(cli)?;
    let (cat, _) = load(cli)?;
    let provs = cat.providers();
    let found = Instance::find(home, cli.family.as_deref(), provider).map_err(Fail::from)?;
    if found.is_none() && !provs.contains_key(provider) {
        return Err(not_found(format!("no provider `{provider}` and no instance of it (aoex prvd list)")));
    }
    let mut v = match &found {
        Some((i, scope, file)) => {
            let fam = if *scope == InstanceScope::Family { cli.family.as_deref() } else { None };
            row(provs.get(provider), provider, Some((i, *scope, fam, file)))
        }
        None => row(provs.get(provider), provider, None),
    };
    let mut failed = false;
    if probe {
        match &found {
            Some((i, _, _)) => {
                let h = probe_instance(cli, i);
                failed = h.status != "ok";
                v["probe"] = json!(h);
            }
            None => return Err(Fail { code: 1, error: "no-instance", message: format!("{provider}: no instance is recorded — nothing to probe (provision, connect or set instance records one)") }),
        }
    }
    if json {
        emit(&v)?;
    } else {
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let offered: Vec<&str> = v["offered"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
        println!("{} — {}", provider, v["title"].as_str().unwrap_or("(no part of it here)"));
        println!("  can be provided as  {}", offered.join(" · "));
        if let Some(m) = v["recipes"].as_object() {
            for (form, fams) in m {
                for f in fams.as_array().into_iter().flatten() {
                    println!("  recipe ({form})  {} — family {}", f["recipe"].as_str().unwrap_or(""), f["family"].as_str().unwrap_or(""));
                }
            }
        }
        if v["set"] == true {
            println!("  provided as         {}{}", s("form"), if v["offered_form"] == false { "  (a form no part offers)" } else { "" });
            println!("  scope               {}", v["family"].as_str().map(|f| format!("family {f}")).unwrap_or_else(|| "estate".into()));
            for (label, k) in [("platform", "platform"), ("runs as", "target"), ("recipe of family", "recipe_family"), ("endpoint", "endpoint"), ("connection", "connection"), ("credentials by", "credentials")] {
                if !s(k).is_empty() {
                    println!("  {label:<19} {}", s(k));
                }
            }
            if let Some(h) = v["health"].as_object() {
                let d = h.get("detail").and_then(|d| d.as_str()).filter(|d| !d.is_empty()).map(|d| format!(" — {d}")).unwrap_or_default();
                println!("  health              {} ({}){d}", h.get("status").and_then(|x| x.as_str()).unwrap_or(""), h.get("at").and_then(|x| x.as_str()).unwrap_or(""));
            }
            if let Some(p) = v["provisioned"].as_object() {
                println!("  provided            {} by {}", p.get("at").and_then(|x| x.as_str()).unwrap_or(""), p.get("by").and_then(|x| x.as_str()).unwrap_or(""));
            }
            for r in v["images"].as_array().into_iter().flatten().rev() {
                let since = r["at"].as_str().filter(|a| !a.is_empty()).map(|a| format!(" (since {a} by {})", r["by"].as_str().unwrap_or(""))).unwrap_or_default();
                let image = r["image"].as_str().unwrap_or("");
                let label = if v["images"].as_array().and_then(|a| a.last()) == Some(r) { "image" } else { "image before" };
                println!("  {label:<19} {image}{since}");
            }
            println!("  file                {}", s("file"));
        } else {
            println!("  provided as         external (the default — no instance is recorded)");
        }
        if let Some(h) = v["probe"].as_object() {
            let d = h.get("detail").and_then(|d| d.as_str()).filter(|d| !d.is_empty()).map(|d| format!(" — {d}")).unwrap_or_default();
            println!("  probe now           {}{d}", h.get("status").and_then(|x| x.as_str()).unwrap_or(""));
        }
    }
    if failed {
        return Err(Fail { code: 1, error: "probe-failed", message: format!("{provider}: the instance is not healthy") });
    }
    Ok(())
}

pub(crate) struct SetArgs<'a> {
    pub provider: &'a str,
    pub form: AnyForm,
    pub platform: Option<&'a str>,
    pub target: Option<&'a str>,
    pub endpoint: Option<&'a str>,
    pub connection: Option<&'a str>,
    pub credentials: Option<&'a str>,
    pub scope: Option<ScopeArg>,
}

/// a card passes an empty flag for "not given"
fn given(o: Option<&str>) -> Option<String> {
    o.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

/// `set instance <provider> --form …`: record the form the estate uses —
/// nothing is started or reached
pub(crate) fn set(cli: &Cli, a: &SetArgs, json: bool) -> Result<(), Fail> {
    let home = home_of(cli)?;
    let (cat, _) = load(cli)?;
    let p = provider_of(&cat, a.provider)?;
    let form = a.form.form();
    let offered = p.delivery();
    if !offered.contains(&form) {
        return Err(Fail { code: 4, error: "refused", message: format!("{}: not offered as {} — its parts offer {} (`delivery:` of specs/providers/{}.yaml)", a.provider, form.as_str(), forms_text(&offered), a.provider) });
    }
    let (scope, family) = scope_of(cli, a.scope)?;
    let file = Instance::file(home, scope, family, a.provider);
    let old = if file.is_file() { Instance::read(&file, a.provider).ok() } else { None };
    let mut i = Instance::new(a.provider, form);
    i.platform = given(a.platform);
    i.target = given(a.target);
    i.endpoint = given(a.endpoint);
    i.connection = given(a.connection);
    i.credentials = given(a.credentials);
    if let Some(o) = &old {
        // the same thing, described again: what AO recorded of it stays
        if o.form == form && o.target == i.target.clone().or(o.target.clone()) {
            i.target = i.target.or(o.target.clone());
            i.platform = i.platform.or(o.platform.clone());
            i.family = o.family.clone();
            i.recipe = o.recipe.clone();
            i.health = o.health.clone();
            i.provisioned = o.provisioned.clone();
            i.images = o.images.clone();
            i.endpoint = i.endpoint.or(o.endpoint.clone());
        }
    }
    if let Some(c) = i.connection.as_deref() {
        if let Some((t, _)) = c.split_once('/') {
            if !p.connections().contains(t) {
                return Err(usage(format!("--connection {c}: provider {} uses no connection type `{t}` (its types: {})", a.provider, p.connections().into_iter().collect::<Vec<_>>().join(", "))));
            }
        }
    }
    i.changed = Some(stamp());
    let problems = i.validate();
    if !problems.is_empty() {
        return Err(usage(problems.join("; ")));
    }
    i.write(&file).map_err(Fail::from)?;
    let from = old.as_ref().map(|o| o.form.as_str()).unwrap_or("external (default)");
    audit("set instance", a.provider, from, form.as_str(), &file.display().to_string());
    if json {
        return emit(&row(Some(&p), a.provider, Some((&i, scope, family, &file))));
    }
    println!("{}: provided as {} → {} ({})", a.provider, from, form.as_str(), file.display());
    Ok(())
}

// ── sdlc executes ───────────────────────────────────────────────────────

/// The `aoex sdlc` call: `aoex` on PATH (the dispatcher), else `aoex-sdlc`
/// beside this binary or on PATH. `AO_PRVD_SDLC` names another program
/// (its leading words split on spaces).
fn sdlc_program() -> Result<Vec<String>, Fail> {
    if let Ok(p) = std::env::var("AO_PRVD_SDLC") {
        let v: Vec<String> = p.split_whitespace().map(str::to_string).collect();
        if !v.is_empty() {
            return Ok(v);
        }
    }
    let on_path = |prog: &str| std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(prog)).find(|f| f.is_file()));
    if let Some(a) = on_path("aoex") {
        return Ok(vec![a.display().to_string(), "sdlc".into()]);
    }
    let beside = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("aoex-sdlc"))).filter(|f| f.is_file());
    if let Some(b) = beside.or_else(|| on_path("aoex-sdlc")) {
        return Ok(vec![b.display().to_string()]);
    }
    Err(Fail { code: 1, error: "no-sdlc", message: "sdlc executes a provider's recipe, and neither `aoex` nor `aoex-sdlc` is on PATH — install family sdlc (it comes with every family)".into() })
}

/// Run `aoex sdlc <args>`: (exit code, stdout, stderr).
fn sdlc(cli: &Cli, args: &[String]) -> Result<(i32, String, String), Fail> {
    let prog = sdlc_program()?;
    let mut c = std::process::Command::new(&prog[0]);
    c.args(&prog[1..]).args(args);
    if let Some(h) = cli.home.as_ref().filter(|h| !h.as_os_str().is_empty()) {
        c.env("AO_HOME", h);
    }
    // the answer is read here: the child speaks JSON whatever the caller asked
    c.env_remove("AO_OUTPUT").env_remove("AO_MODE");
    let o = c.output().map_err(|e| Fail::from(format!("{}: {e}", prog[0])))?;
    Ok((o.status.code().unwrap_or(1), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned()))
}

pub(crate) struct ProvisionArgs<'a> {
    pub provider: &'a str,
    pub form: RunForm,
    pub platform: &'a str,
    pub name: Option<&'a str>,
    pub set: &'a [String],
    pub secret: &'a [String],
    pub scope: Option<ScopeArg>,
    pub persist: PersistArg,
    pub dry_run: bool,
}

/// `--persist`: is the container installed as a unit that survives a reboot?
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum PersistArg {
    /// the estate's instance: a unit where sdlc can install one
    Auto,
    True,
    False,
}

/// What `provision` asks of sdlc (`--persist <word>`; None = nothing: no
/// unit). `auto`: the ESTATE's instance gets a unit where one can be
/// installed — sdlc says so (a container, this host's Podman, a unit
/// directory the user writes) — a family's own instance gets none.
pub(crate) fn persists(arg: PersistArg, scope: InstanceScope) -> Option<&'static str> {
    match (arg, scope) {
        (PersistArg::True, _) => Some("true"),
        (PersistArg::False, _) => None,
        (PersistArg::Auto, InstanceScope::Estate) => Some("auto"),
        (PersistArg::Auto, InstanceScope::Family) => None,
    }
}

/// `provision <provider> --form container|vm --platform P`
pub(crate) fn provision(cli: &Cli, a: &ProvisionArgs, json: bool) -> Result<(), Fail> {
    let home = home_of(cli)?;
    let (cat, _) = load(cli)?;
    let p = provider_of(&cat, a.provider)?;
    let form = a.form.form();
    let refused = |m: String| Fail { code: 4, error: "refused", message: m };
    let platform = a.platform.trim();
    if platform.is_empty() || platform.starts_with('-') {
        return Err(usage(format!("--platform: the {} platform it runs on (aoex {} list platforms)", form.runs_on().unwrap_or(""), form.runs_on().unwrap_or(""))));
    }
    // the family whose recipe runs: the one named, else the only one
    let all = p.recipes(form);
    let parts: Vec<&&Located> = all.iter().filter(|l| cli.family.as_deref().is_none_or(|f| l.family == f)).collect();
    let l = match parts.as_slice() {
        [] if all.is_empty() => {
            return Err(refused(format!(
                "{}: not offered as a {} — its parts offer {}; a family that needs it that way adds `delivery.{}` and the recipe to its part",
                a.provider,
                form.as_str(),
                forms_text(&p.delivery()),
                form.as_str()
            )))
        }
        [] => return Err(refused(format!("{}: family {} holds no {} recipe of it (families that do: {})", a.provider, cli.family.as_deref().unwrap_or(""), form.as_str(), all.iter().map(|l| l.family.as_str()).collect::<Vec<_>>().join(", ")))),
        [one] => **one,
        many => return Err(usage(format!("{}: several families hold a {} recipe of it — which one runs? --family {}", a.provider, form.as_str(), many.iter().map(|l| l.family.as_str()).collect::<Vec<_>>().join(" | ")))),
    };
    let (recipe, findings) = l.recipe(form).unwrap_or((None, Vec::new()));
    let errors: Vec<String> = findings.iter().filter(|f| f.level == Level::Error).map(|f| f.to_string()).collect();
    let Some(recipe) = recipe.filter(|_| errors.is_empty()) else {
        return Err(refused(format!("{}: its {} recipe is not sound (aoex prvd check --provider {}):\n  {}", a.provider, form.as_str(), a.provider, errors.join("\n  "))));
    };
    let recipe_file = l.recipe_file(form).unwrap_or_default();
    let (scope, family) = scope_of(cli, a.scope)?;
    let file = Instance::file(home, scope, family, a.provider);
    if let Some(old) = file.is_file().then(|| Instance::read(&file, a.provider)).transpose().map_err(Fail::from)? {
        if old.form.provisioned() && old.provisioned.is_some() && !a.dry_run {
            return Err(refused(format!("{}: already provided as a {} ({}) — `aoex prvd deprovision --provider {}` first", a.provider, old.form.as_str(), old.target.as_deref().unwrap_or(""), a.provider)));
        }
    }
    let name = given(a.name).unwrap_or_else(|| recipe.default_name());
    let mut args: Vec<String> = ["provider", "install", "--provider", a.provider, "--family", &l.family, "--recipe"].iter().map(|s| s.to_string()).collect();
    args.push(recipe_file.display().to_string());
    args.extend(["--form".to_string(), form.as_str().into(), "--platform".into(), platform.into(), "--name".into(), name.clone()]);
    for s in a.set.iter().filter(|s| !s.trim().is_empty()) {
        if !s.contains('=') {
            return Err(usage(format!("--set {s}: <setting>=<value>")));
        }
        args.extend(["--set".to_string(), s.clone()]);
    }
    for s in a.secret.iter().filter(|s| !s.trim().is_empty()) {
        match s.split_once('=') {
            Some((_, r)) if r.starts_with("file:/") => args.extend(["--secret".to_string(), s.clone()]),
            _ => return Err(usage(format!("--secret {}: <secret>=file:/path — a private file; never the secret", s.split('=').next().unwrap_or("")))),
        }
    }
    args.extend(["--output".to_string(), "json".into()]);
    let persist = persists(a.persist, scope);
    if let Some(p) = persist {
        args.extend(["--persist".to_string(), p.into()]);
    }
    if a.dry_run {
        args.extend(["--dry-run".to_string(), "true".into()]);
    }
    let (code, out, err) = sdlc(cli, &args)?;
    let v: Value = serde_json::from_str(&out).map_err(|_| Fail { code: 1, error: "sdlc-failed", message: format!("aoex sdlc provider install --provider {}: exit {code}\n{}{}", a.provider, out, err) })?;
    if v["error"].is_string() && v["started"] != true && code == 2 {
        // sdlc refused the call (a unit on a remote engine, a VM as a unit)
        return Err(usage(format!("{}: {}", a.provider, v["error"].as_str().unwrap_or(""))));
    }
    let healthy = v["health"]["status"] == "ok";
    if a.dry_run {
        if json {
            return emit(&json!({ "dry_run": true, "provider": a.provider, "form": form.as_str(), "platform": platform, "family": l.family, "recipe": rel(&recipe_file, &l.root()), "persist": persist, "would": v, "instance": file.display().to_string() }));
        }
        println!("DRY RUN — {} would be provided as a {} on {} (recipe {} of family {}); it was not run", a.provider, form.as_str(), platform, rel(&recipe_file, &l.root()), l.family);
        for c in v["calls"].as_array().into_iter().flatten() {
            println!("  would run: {}", c.as_str().unwrap_or(""));
        }
        if let Some(why) = v["persist_note"].as_str() {
            println!("  {why}");
        }
        println!("  would record: {}", file.display());
        return Ok(());
    }
    if v["started"] != true {
        // nothing runs: nothing is recorded
        return Err(Fail { code: 1, error: "provision-failed", message: format!("{}: not provided — {}{}", a.provider, v["error"].as_str().unwrap_or("the recipe did not start it"), if err.trim().is_empty() { String::new() } else { format!("\n{}", err.trim()) }) });
    }
    let mut i = Instance::new(a.provider, form);
    i.platform = Some(platform.to_string());
    i.target = v["target"].as_str().map(str::to_string);
    i.family = Some(l.family.clone());
    i.recipe = Some(rel(&recipe_file, &l.root()));
    i.endpoint = v["endpoint"].as_str().filter(|e| !e.is_empty()).map(str::to_string);
    i.health = Some(InstanceHealth { status: v["health"]["status"].as_str().unwrap_or("unknown").to_string(), at: lc::iso(lc::now()), detail: v["health"]["detail"].as_str().unwrap_or("").to_string() });
    i.provisioned = Some(stamp());
    i.write(&file).map_err(Fail::from)?;
    audit("provision", a.provider, "—", form.as_str(), i.target.as_deref().unwrap_or(""));
    if json {
        emit(&json!({ "provider": a.provider, "form": form.as_str(), "instance": row(Some(&p), a.provider, Some((&i, scope, family, &file))), "sdlc": v }))?;
    } else {
        println!("{}: provided as a {} — {} on {}", a.provider, form.as_str(), i.target.as_deref().unwrap_or(""), platform);
        if let Some(e) = &i.endpoint {
            println!("  reached at {e}");
        }
        println!("  health {}{}", i.health.as_ref().map(|h| h.status.as_str()).unwrap_or(""), i.health.as_ref().filter(|h| !h.detail.is_empty()).map(|h| format!(" — {}", h.detail)).unwrap_or_default());
        match (v["persist"]["unit"].as_str(), v["persist_note"].as_str()) {
            (Some(u), _) => println!("  unit {u} — {}", v["boot"].as_str().unwrap_or("")),
            (None, Some(why)) => println!("  {why}; it runs until the host stops"),
            (None, None) => println!("  no unit: it runs until the host stops (--persist true installs one on this host's Podman)"),
        }
        println!("  recorded in {}", file.display());
    }
    if !healthy {
        return Err(Fail { code: 1, error: "unhealthy", message: format!("{}: it was started but its health check failed — `aoex prvd show instance --provider {} --probe true`, or deprovision it", a.provider, a.provider) });
    }
    Ok(())
}

/// `deprovision <provider>`: sdlc stops and removes the container or VM;
/// the instance file goes (the provider is external again), its settings stay
pub(crate) fn deprovision(cli: &Cli, provider: &str, purge: bool, dry_run: bool, json: bool) -> Result<(), Fail> {
    let home = home_of(cli)?;
    let Some((i, scope, file)) = Instance::find(home, cli.family.as_deref(), provider).map_err(Fail::from)? else {
        return Err(not_found(format!("{provider}: no instance is recorded — nothing to deprovision")));
    };
    if !i.form.provisioned() {
        return Err(Fail { code: 4, error: "refused", message: format!("{provider}: it is an external system — AO does not run it; `aoex prvd set instance` changes the record") });
    }
    let mut args: Vec<String> = ["provider", "uninstall", "--provider", provider, "--output", "json"].iter().map(|s| s.to_string()).collect();
    if purge {
        args.extend(["--purge".to_string(), "true".into()]);
    }
    if dry_run {
        args.extend(["--dry-run".to_string(), "true".into()]);
    }
    let (code, out, err) = sdlc(cli, &args)?;
    let v: Value = serde_json::from_str(&out).map_err(|_| Fail { code: 1, error: "sdlc-failed", message: format!("aoex sdlc provider uninstall --provider {provider}: exit {code}\n{out}{err}") })?;
    if dry_run {
        if json {
            return emit(&json!({ "dry_run": true, "provider": provider, "would": v, "instance": file.display().to_string() }));
        }
        println!("DRY RUN — {} ({} {}) would be stopped and removed; it was not run", provider, i.form.as_str(), i.target.as_deref().unwrap_or(""));
        for c in v["calls"].as_array().into_iter().flatten() {
            println!("  would run: {}", c.as_str().unwrap_or(""));
        }
        println!("  would remove: {}", file.display());
        return Ok(());
    }
    if code != 0 || v["removed"] != true {
        return Err(Fail { code: 1, error: "deprovision-failed", message: format!("{provider}: not removed — {}{}", v["error"].as_str().unwrap_or("sdlc could not remove it"), if err.trim().is_empty() { String::new() } else { format!("\n{}", err.trim()) }) });
    }
    std::fs::remove_file(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    audit("deprovision", provider, i.form.as_str(), "external (default)", i.target.as_deref().unwrap_or(""));
    if json {
        return emit(&json!({ "provider": provider, "removed": true, "was": { "form": i.form, "target": i.target, "scope": scope.as_str() }, "sdlc": v }));
    }
    println!("{}: the {} {} is removed — it is external again (no instance recorded)", provider, i.form.as_str(), i.target.as_deref().unwrap_or(""));
    for l in v["left"].as_array().into_iter().flatten() {
        println!("  not purged: {}", l.as_str().unwrap_or(""));
    }
    Ok(())
}

/// The instance AO runs (a container or a VM), or why the verb does not
/// apply.
fn run_instance(cli: &Cli, provider: &str, verb: &str) -> Result<(Instance, InstanceScope, PathBuf), Fail> {
    let home = home_of(cli)?;
    let Some((i, scope, file)) = Instance::find(home, cli.family.as_deref(), provider).map_err(Fail::from)? else {
        return Err(not_found(format!("{provider}: no instance is recorded — nothing to {verb} (aoex prvd provision --provider {provider} --form container|vm --platform <platform>)")));
    };
    if !i.form.provisioned() || i.provisioned.is_none() {
        return Err(Fail { code: 4, error: "refused", message: format!("{provider}: AO does not run it ({}) — {verb} is for a container or a VM that `aoex prvd provision` started", if i.form.provisioned() { "its instance was recorded by hand" } else { "it is an external system" }) });
    }
    Ok((i, scope, file))
}

/// sdlc's answer, or why there is none.
fn sdlc_json(cli: &Cli, what: &str, provider: &str, args: &[String]) -> Result<(i32, Value, String), Fail> {
    let (code, out, err) = sdlc(cli, args)?;
    let v: Value = serde_json::from_str(&out).map_err(|_| Fail { code: 1, error: "sdlc-failed", message: format!("aoex sdlc provider {what} --provider {provider}: exit {code}\n{out}{err}") })?;
    Ok((code, v, err))
}

/// What an update came to, as the audit says it: `updated`, `rolled back`
/// (the image before runs again and is healthy), or `failed` (neither).
fn update_outcome(v: &Value) -> &'static str {
    if v["updated"] == true {
        "updated"
    } else if v["rolled_back"] == true {
        "rolled back"
    } else {
        "failed"
    }
}

fn health_of(v: &Value) -> Option<InstanceHealth> {
    v["health"]["status"].as_str().map(|s| InstanceHealth { status: s.to_string(), at: lc::iso(lc::now()), detail: v["health"]["detail"].as_str().unwrap_or("").to_string() })
}

/// `start <provider>` · `stop <provider>`: what AO runs for the provider —
/// through its unit, or its engine — and the instance's health kept
pub(crate) fn power(cli: &Cli, provider: &str, start: bool, dry_run: bool, json: bool) -> Result<(), Fail> {
    let verb = if start { "start" } else { "stop" };
    let (mut i, _scope, file) = run_instance(cli, provider, verb)?;
    let mut args: Vec<String> = ["provider", verb, "--provider", provider, "--output", "json"].iter().map(|s| s.to_string()).collect();
    if dry_run {
        args.extend(["--dry-run".to_string(), "true".into()]);
    }
    let (code, v, err) = sdlc_json(cli, verb, provider, &args)?;
    let target = i.target.clone().unwrap_or_default();
    if dry_run {
        if json {
            return emit(&json!({ "dry_run": true, "provider": provider, "form": i.form, "target": target, "would": v }));
        }
        println!("DRY RUN — {provider} ({} {target}) would be {}; it was not run", i.form.as_str(), if start { "started" } else { "stopped" });
        for c in v["calls"].as_array().into_iter().flatten() {
            println!("  would run: {}", c.as_str().unwrap_or(""));
        }
        return Ok(());
    }
    if v["changed"] != true {
        return Err(Fail { code: 1, error: if start { "start-failed" } else { "stop-failed" }, message: format!("{provider}: not {} — {}{}", if start { "started" } else { "stopped" }, v["error"].as_str().unwrap_or("sdlc could not"), if err.trim().is_empty() || v["error"].is_string() { String::new() } else { format!("\n{}", err.trim()) }) });
    }
    i.health = health_of(&v).or(i.health);
    i.write(&file).map_err(Fail::from)?;
    audit(verb, provider, i.form.as_str(), i.form.as_str(), &target);
    if json {
        emit(&json!({ "provider": provider, "form": i.form, "target": target, if start { "started" } else { "stopped" }: true, "health": i.health, "sdlc": v }))?;
    } else if start {
        println!("{provider}: the {} {target} is started — health {}{}", i.form.as_str(), i.health.as_ref().map(|h| h.status.as_str()).unwrap_or(""), i.health.as_ref().filter(|h| !h.detail.is_empty()).map(|h| format!(" — {}", h.detail)).unwrap_or_default());
    } else {
        println!("{provider}: the {} {target} is stopped — its instance and its data stay", i.form.as_str());
        if let Some(n) = v["note"].as_str() {
            println!("  {n}");
        }
    }
    if code != 0 {
        return Err(Fail { code: 1, error: "unhealthy", message: format!("{provider}: it was started but its health check failed — {}", v["error"].as_str().unwrap_or("")) });
    }
    Ok(())
}

/// `--image previous`: the image that ran before the one that runs now. No
/// image is named so: a pinned one has a tag or a digest.
const PREVIOUS: &str = "previous";

/// `update <provider> --image I | --set tag=…`: the container made again
/// from its recipe with a new pinned image; rolled back when not healthy
pub(crate) fn update(cli: &Cli, provider: &str, image: Option<&str>, set: &[String], dry_run: bool, json: bool) -> Result<(), Fail> {
    let (mut i, _scope, file) = run_instance(cli, provider, "update")?;
    if i.form != Form::Container {
        return Err(Fail { code: 4, error: "refused", message: format!("{provider}: AO runs it as a {} — an update by a new image is a container's; a VM is updated inside its guest", i.form.as_str()) });
    }
    let mut image = given(image);
    if image.as_deref() == Some(PREVIOUS) {
        let before = i.previous_image().map(str::to_string);
        image = Some(before.ok_or_else(|| Fail { code: 4, error: "refused", message: format!("{provider}: no image before the one that runs is known — it was not updated since images are kept; name the image") })?);
    }
    let sets: Vec<&String> = set.iter().filter(|s| !s.trim().is_empty()).collect();
    if image.is_none() && sets.is_empty() {
        return Err(usage("what changes? --image <pinned image> (a tag that is not `latest`, or a digest), or --set <setting>=<value> (the recipe's image with a new tag)"));
    }
    let mut args: Vec<String> = ["provider", "update", "--provider", provider, "--output", "json"].iter().map(|s| s.to_string()).collect();
    if let Some(img) = &image {
        args.extend(["--image".to_string(), img.clone()]);
    }
    for s in sets {
        if !s.contains('=') {
            return Err(usage(format!("--set {s}: <setting>=<value>")));
        }
        args.extend(["--set".to_string(), s.clone()]);
    }
    if dry_run {
        args.extend(["--dry-run".to_string(), "true".into()]);
    }
    let (code, v, err) = sdlc_json(cli, "update", provider, &args)?;
    let target = i.target.clone().unwrap_or_default();
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    if code == 2 {
        // sdlc refused the call: an image that is not pinned, a setting the recipe has not
        return Err(usage(format!("{provider}: {}", v["error"].as_str().map(str::to_string).unwrap_or_else(|| err.trim().to_string()))));
    }
    if dry_run {
        if json {
            return emit(&json!({ "dry_run": true, "provider": provider, "target": target, "from": s("from"), "to": s("to"), "would": v }));
        }
        println!("DRY RUN — {provider} ({target}) would be updated: {} → {}; it was not run", s("from"), s("to"));
        for c in v["calls"].as_array().into_iter().flatten() {
            println!("  would run: {}", c.as_str().unwrap_or(""));
        }
        return Ok(());
    }
    // what runs now — the new image, or the one before again — is what the instance says
    i.health = health_of(&v).or(i.health);
    if v["updated"] == true {
        if let Some(e) = v["endpoint"].as_str().filter(|e| !e.is_empty()) {
            i.endpoint = Some(e.to_string());
        }
        i.runs(&s("from"), &s("to"), &stamp());
    }
    i.write(&file).map_err(Fail::from)?;
    audit("update", provider, &s("from"), &s("to"), update_outcome(&v));
    if json {
        emit(&json!({ "provider": provider, "target": target, "updated": v["updated"] == true, "rolled_back": v["rolled_back"] == true, "from": s("from"), "to": s("to"), "health": i.health, "sdlc": v }))?;
    } else if v["updated"] == true {
        println!("{provider}: {target} is updated: {} → {} — health ok", s("from"), s("to"));
    }
    if v["updated"] != true {
        return Err(Fail { code: 1, error: if v["rolled_back"] == true { "rolled-back" } else { "update-failed" }, message: format!("{provider}: not updated — {}", v["error"].as_str().unwrap_or("sdlc could not update it")) });
    }
    Ok(())
}

pub(crate) struct ConnectArgs<'a> {
    pub provider: &'a str,
    pub endpoint: &'a str,
    pub credentials: Option<&'a str>,
    pub ty: Option<&'a str>,
    pub name: Option<&'a str>,
    pub field: &'a [String],
    pub secret_field: Option<&'a str>,
    pub endpoint_field: Option<&'a str>,
    pub replace: bool,
    pub scope: Option<ScopeArg>,
    pub dry_run: bool,
}

/// The field of a connection type the endpoint goes in: the one named,
/// else its first `url` field, else a field named like one.
fn endpoint_field(ty: &ConnType, named: Option<&str>) -> Result<String, Fail> {
    if let Some(n) = named {
        return if ty.fields.contains_key(n) { Ok(n.to_string()) } else { Err(usage(format!("--endpoint-field {n}: connection type {} has no such field (its fields: {})", ty.ty, ty.fields.keys().cloned().collect::<Vec<_>>().join(", ")))) };
    }
    for want in ["base_url", "url", "endpoint", "address", "server", "host"] {
        if ty.fields.contains_key(want) {
            return Ok(want.to_string());
        }
    }
    ty.fields
        .iter()
        .find(|(_, d)| d.kind.as_deref() == Some("url"))
        .map(|(k, _)| k.clone())
        .ok_or_else(|| usage(format!("connection type {} has no endpoint field I can tell — name it: --endpoint-field <field> (its fields: {})", ty.ty, ty.fields.keys().cloned().collect::<Vec<_>>().join(", "))))
}

/// A credentials reference as a connection file's key and value:
/// `env:NAME` → `<field>_env`, `file:/path` → `<field>_file`, a store
/// reference (`vault:<connection>/<path>#<field>` · `keyfile:` ·
/// `vault-kv:` · `vault-transit:`) → `<field>_ref`.
pub(crate) fn secret_key(field: &str, reference: &str) -> Result<(String, String), String> {
    match reference.split_once(':') {
        Some(("env", n)) if is_reference(reference) => Ok((format!("{field}_env"), n.to_string())),
        Some(("file", p)) if is_reference(reference) => Ok((format!("{field}_file"), p.to_string())),
        // a field of a KV v2 secret, read through the `vault` connection named
        // (HashiCorp Vault or OpenBao) — its shape is checked before it is written
        Some(("vault", r)) => prvd_conn::KvRef::parse(r).map(|k| (format!("{field}_ref"), format!("vault:{}/{}#{}", k.connection, k.path, k.field))).map_err(|e| format!("--credentials: {e}")),
        Some(("keyfile" | "vault-kv" | "vault-transit", r)) if !r.is_empty() => Ok((format!("{field}_ref"), reference.to_string())),
        _ => Err("--credentials: a reference — env:NAME, file:/path (mode 0600), vault:<connection>/<path>#<field>, or a store reference keyfile:… · vault-kv:… — never the secret itself".to_string()),
    }
}

/// `connect <provider> --endpoint … --credentials …`: an external system
pub(crate) fn connect(cli: &Cli, a: &ConnectArgs, json: bool) -> Result<(), Fail> {
    let home = home_of(cli)?;
    let (cat, _) = load(cli)?;
    let p = provider_of(&cat, a.provider)?;
    if !p.delivery().contains(&Form::External) {
        return Err(Fail { code: 4, error: "refused", message: format!("{}: not offered as an external system — its parts offer {}", a.provider, forms_text(&p.delivery())) });
    }
    let endpoint = a.endpoint.trim();
    if endpoint.is_empty() || endpoint.starts_with('-') || host_port(endpoint).is_none() {
        return Err(usage(format!("--endpoint `{endpoint}`: where the system answers — a URL or host:port (https://sso.example.com, db1.example.com:5432)")));
    }
    let credentials = given(a.credentials);
    let (scope, family) = scope_of(cli, a.scope)?;
    let file = Instance::file(home, scope, family, a.provider);
    // the connection type: the one named, else the provider's only one
    let conns = p.connections();
    let ty_name = match given(a.ty) {
        Some(t) if conns.contains(&t) => Some(t),
        Some(t) => return Err(usage(format!("--type {t}: provider {} uses no such connection type (its types: {})", a.provider, if conns.is_empty() { "none".to_string() } else { conns.iter().cloned().collect::<Vec<_>>().join(", ") }))),
        None if conns.len() > 1 => return Err(usage(format!("{}: reached by several connection types — which one? --type {}", a.provider, conns.iter().cloned().collect::<Vec<_>>().join(" | ")))),
        None => conns.iter().next().cloned(),
    };
    let mut i = Instance::new(a.provider, Form::External);
    i.endpoint = Some(endpoint.to_string());
    let mut plan: Vec<String> = Vec::new();
    let mut conn_file: Option<(PathBuf, String)> = None;
    match &ty_name {
        Some(t) => {
            let all = types(cli)?;
            let ty = all.get(t).ok_or_else(|| not_found(format!("connection type `{t}` is not defined (ao-prvd specs/connections/{t}.yaml)")))?;
            let name = given(a.name).unwrap_or_else(|| "main".into());
            if !prvd_conn::valid_name(&name) {
                return Err(usage(format!("--name {name}: a connection name (letters, digits, - _ .)")));
            }
            let mut m = serde_yaml::Mapping::new();
            m.insert(endpoint_field(ty, a.endpoint_field)?.into(), endpoint.into());
            for f in a.field.iter().filter(|f| !f.trim().is_empty()) {
                let Some((k, v)) = f.split_once('=') else { return Err(usage(format!("--field {f}: <field>=<value>"))) };
                if ty.secrets.iter().any(|s| s == k) || prvd_conn::is_secret_like(k) {
                    return Err(usage(format!("--field {k}: a secret is never written into a connection — --credentials <reference> (--secret-field {k})")));
                }
                if !ty.fields.contains_key(k) && ty.variants.is_empty() {
                    return Err(usage(format!("--field {k}: connection type {t} has no such field (its fields: {})", ty.fields.keys().cloned().collect::<Vec<_>>().join(", "))));
                }
                m.insert(k.into(), serde_yaml::from_str::<serde_yaml::Value>(v).unwrap_or_else(|_| v.into()));
            }
            match (&credentials, a.secret_field.map(str::to_string).or_else(|| ty.secrets.first().cloned())) {
                (Some(c), Some(field)) => {
                    if !ty.secrets.contains(&field) && ty.variants.is_empty() {
                        return Err(usage(format!("--secret-field {field}: connection type {t} has no such secret (its secrets: {})", ty.secrets.join(", "))));
                    }
                    let (k, v) = secret_key(&field, c).map_err(usage)?;
                    m.insert(k.into(), v.into());
                }
                (Some(_), None) => return Err(usage(format!("--credentials: connection type {t} declares no secret — name its field: --secret-field <field>"))),
                (None, _) => {}
            }
            let dir = match (scope, family) {
                (InstanceScope::Family, Some(f)) => home.join("config").join(f).join("connections").join(t),
                _ => resolver(cli)?.shared.join(t),
            };
            let cf = dir.join(format!("{name}.yaml"));
            if cf.is_file() && !a.replace {
                return Err(Fail { code: 4, error: "refused", message: format!("the connection {t}/{name} exists ({}) — --replace true writes it again, --name <other> makes another", cf.display()) });
            }
            let text = format!(
                "# The connection {t}/{name} of provider {} — written by `aoex prvd connect`.\n# A secret is only referenced (<field>_env · <field>_file · <field>_ref).\n{}",
                a.provider,
                serde_yaml::to_string(&m).map_err(|e| e.to_string())?
            );
            // it reads as a connection of its type before it is written
            ty.instance(&name, &cf, prvd_conn::ConnScope::Shared, &text).map_err(|e| usage(e.to_string()))?;
            plan.push(format!("write the connection {t}/{name}: {}", cf.display()));
            i.connection = Some(format!("{t}/{name}"));
            conn_file = Some((cf, text));
        }
        None => {
            if let Some(c) = &credentials {
                if !is_reference(c) {
                    return Err(usage("--credentials: a reference — env:NAME, file:/path (mode 0600) or vault:<connection>/<path>#<field> — never the secret itself"));
                }
            }
            i.credentials = credentials.clone();
        }
    }
    plan.push(format!("record the instance (external, {endpoint}): {}", file.display()));
    if a.dry_run {
        if json {
            return emit(&json!({ "dry_run": true, "provider": a.provider, "form": "external", "endpoint": endpoint, "connection": i.connection, "would": plan }));
        }
        println!("DRY RUN — {} would be connected as an external system at {endpoint}; nothing was written", a.provider);
        for l in &plan {
            println!("  would {l}");
        }
        return Ok(());
    }
    let old = if file.is_file() { Instance::read(&file, a.provider).ok() } else { None };
    if let Some(o) = old.as_ref().filter(|o| o.form.provisioned() && o.provisioned.is_some()) {
        return Err(Fail { code: 4, error: "refused", message: format!("{}: AO runs it as a {} ({}) — `aoex prvd deprovision --provider {}` first", a.provider, o.form.as_str(), o.target.as_deref().unwrap_or(""), a.provider) });
    }
    if let Some((cf, text)) = &conn_file {
        let dir = cf.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        std::fs::write(cf, text).map_err(|e| format!("{}: {e}", cf.display()))?;
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(cf, std::fs::Permissions::from_mode(0o640));
    }
    // its health now: the secret can be read, the endpoint answers
    let mut problems = Vec::new();
    if let Some(c) = &credentials {
        let readable = match c.split_once(':') {
            Some(("env", n)) => prvd_conn::SecretRef::Env(n.to_string()).probe().map_err(|e| e.to_string()),
            Some(("file", f)) => prvd_conn::secret_file(Path::new(f)).map(drop).map_err(|e| e.to_string()),
            // read through the vault connection now, and dropped: only that it can be read is kept
            Some(("vault", _)) => prvd_conn::Reference::parse(c).map_err(|e| e.to_string()).and_then(|r| read_reference(cli, &r).map(drop).map_err(|f| f.message)),
            _ => Ok(()),
        };
        if let Err(e) = readable {
            problems.push(format!("credentials: {e}"));
        }
    }
    if let Err(e) = reach(endpoint) {
        problems.push(e);
    }
    i.health = Some(InstanceHealth { status: if problems.is_empty() { "ok" } else { "failed" }.into(), at: lc::iso(lc::now()), detail: problems.join("; ") });
    i.provisioned = Some(stamp());
    i.write(&file).map_err(Fail::from)?;
    audit("connect", a.provider, old.as_ref().map(|o| o.form.as_str()).unwrap_or("external (default)"), "external", endpoint);
    if json {
        emit(&json!({ "provider": a.provider, "form": "external", "instance": row(Some(&p), a.provider, Some((&i, scope, family, &file))) }))?;
    } else {
        println!("{}: connected as an external system at {endpoint}", a.provider);
        if let Some(c) = &i.connection {
            println!("  connection {c} ({})", conn_file.as_ref().map(|(f, _)| f.display().to_string()).unwrap_or_default());
        }
        println!("  health {}{}", if problems.is_empty() { "ok" } else { "failed" }, if problems.is_empty() { String::new() } else { format!(" — {}", problems.join("; ")) });
        println!("  recorded in {}", file.display());
    }
    if !problems.is_empty() {
        return Err(Fail { code: 1, error: "unhealthy", message: format!("{}: recorded, but it is not reached — {}", a.provider, problems.join("; ")) });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // tests: connect, show instance
    #[test]
    fn an_endpoint_names_its_host_and_port() {
        assert_eq!(host_port("https://sso.example.com"), Some(("sso.example.com".into(), 443)));
        assert_eq!(host_port("http://127.0.0.1:8180/auth"), Some(("127.0.0.1".into(), 8180)));
        assert_eq!(host_port("tcp://db1:5432"), Some(("db1".into(), 5432)));
        assert_eq!(host_port("db1.example.com:5432"), Some(("db1.example.com".into(), 5432)));
        assert_eq!(host_port("postgresql://app@db1/x"), Some(("db1".into(), 5432)));
        assert_eq!(host_port("https://[::1]:8443/"), Some(("::1".into(), 8443)));
        assert_eq!(host_port("tcp://db1"), None);
        assert_eq!(host_port("https://"), None);
    }

    // tests: connect
    #[test]
    fn credentials_are_a_reference_never_a_secret() {
        assert_eq!(secret_key("client_secret", "env:KC_SECRET").unwrap(), ("client_secret_env".into(), "KC_SECRET".into()));
        assert_eq!(secret_key("token", "file:/etc/ao/token").unwrap(), ("token_file".into(), "/etc/ao/token".into()));
        assert_eq!(secret_key("token", "vault-kv:addr=https://v;path=a;field=b").unwrap().0, "token_ref");
        // the vault: reference the GUI offers: a field of a KV v2 secret behind a vault connection
        assert_eq!(secret_key("client_secret", "vault:main/ao/sso#client_secret").unwrap(), ("client_secret_ref".into(), "vault:main/ao/sso#client_secret".into()));
        assert_eq!(secret_key("token", "vault:api#token").unwrap().1, "vault:default/api#token", "no connection named: the connection `default`");
        for bad in ["vault:", "vault:main/ao/sso", "vault:main/../x#f", "vault:#f"] {
            assert!(secret_key("token", bad).is_err(), "{bad}");
        }
        for bad in ["hunter2", "env:", "file:relative", "password:x", "env:A B"] {
            assert!(secret_key("token", bad).is_err(), "{bad}");
        }
    }
}

#[cfg(test)]
mod persist_tests {
    use super::*;

    // tests: stop, start
    #[test]
    fn a_stop_leaves_the_instance_with_the_health_sdlc_says() {
        let stopped = json!({ "changed": true, "health": { "status": "stopped", "detail": "stopped by op1" } });
        let h = health_of(&stopped).unwrap();
        assert_eq!((h.status.as_str(), h.detail.as_str()), ("stopped", "stopped by op1"));
        assert!(!h.at.is_empty(), "when it was seen");
        // an answer without a health (a refusal) changes nothing of the instance's
        assert!(health_of(&json!({ "changed": false, "error": "systemctl --user stop x.service — exit 1" })).is_none());
    }

    // tests: update
    #[test]
    fn an_update_is_audited_as_updated_rolled_back_or_failed() {
        assert_eq!(update_outcome(&json!({ "updated": true, "rolled_back": false })), "updated");
        assert_eq!(update_outcome(&json!({ "updated": false, "rolled_back": true })), "rolled back");
        assert_eq!(update_outcome(&json!({ "updated": false, "rolled_back": false })), "failed", "the image before is not healthy either");
        assert_eq!(update_outcome(&json!({})), "failed");
    }

    // tests: provision
    #[test]
    fn the_estates_instance_asks_for_a_unit_where_one_can_be() {
        use InstanceScope::{Estate, Family};
        assert_eq!(persists(PersistArg::Auto, Estate), Some("auto"), "sdlc installs it where it can and says why where not");
        assert_eq!(persists(PersistArg::Auto, Family), None, "a family's own instance: no unit unless asked");
        assert_eq!(persists(PersistArg::True, Family), Some("true"));
        assert_eq!(persists(PersistArg::False, Estate), None);
    }
}
