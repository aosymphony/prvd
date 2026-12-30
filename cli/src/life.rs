//! THE LIFECYCLE VERBS (provider-concept §2.1c, user 2026-11-06 "yes to all
//! three, build it"): a provider's state per (provider, family) at this
//! installation — status, activate · deactivate · suspend · resume, probe,
//! admit (the host's question), audit. The decisions and the probe results
//! live in prvd-lifecycle's files under $AO_DATA/state/prvd; the rights are
//! the router's (each verb's card names provider-admin or provider-operator).

use super::*;
use prvd_lifecycle as lc;

/// the provider's parts a family holds — the verbs act on one family's part
pub(crate) fn part_of<'a>(cat: &'a Catalogue, family: &str, provider: &str) -> Result<&'a Located, Fail> {
    cat.parts
        .iter()
        .find(|l| l.family == family && (l.part.provider == provider || names_of(l).iter().any(|n| n == provider)))
        .ok_or_else(|| {
            let held: Vec<&str> = cat.parts.iter().filter(|l| l.family == family).map(|l| l.part.provider.as_str()).collect();
            not_found(format!(
                "family {family} uses no provider `{provider}` ({})",
                if held.is_empty() { "it holds no provider part".to_string() } else { format!("it uses: {}", held.join(", ")) }
            ))
        })
}

/// the words that select the part in its family: the provider id, the
/// family's alias, every contribution's name
pub(crate) fn names_of(l: &Located) -> Vec<String> {
    let mut v = vec![l.part.provider.clone()];
    if let Some(a) = l.part.aliases.get(&l.family) {
        v.push(a.clone());
    }
    for c in &l.part.contributes {
        v.push(c.name.clone());
    }
    v.sort();
    v.dedup();
    v
}

/// built in (shipped with its family, every contribution linked in) →
/// active without a record; an external drop-in waits for `activate`
pub(crate) fn default_of(l: &Located) -> Option<lc::Decision> {
    let builtin = l.source == prvd_manifest::Source::Family && l.part.contributes.iter().all(|c| c.load == prvd_manifest::Load::Builtin);
    builtin.then_some(lc::Decision::Active)
}

fn family_of(cli: &Cli) -> Result<&str, Fail> {
    cli.family.as_deref().ok_or_else(|| usage("which family's use of the provider? --family <family> (or `aoex prvd <family> …`)"))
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

fn data(cli: &Cli) -> PathBuf {
    let _ = cli;
    lc::data_dir()
}

/// `--until`: a duration from now (`30m`, `2h`, `3d`), epoch seconds, or
/// an RFC 3339 UTC time (`2026-11-07T06:00:00Z`)
pub(crate) fn parse_until(s: &str, now: i64) -> Result<i64, Fail> {
    let s = s.trim();
    if let Some((n, unit)) = s.char_indices().last().map(|(i, c)| (&s[..i], c)) {
        let mul = match unit {
            'm' => Some(60),
            'h' => Some(3600),
            'd' => Some(86_400),
            'w' => Some(7 * 86_400),
            _ => None,
        };
        if let (Some(m), Ok(v)) = (mul, n.parse::<i64>()) {
            return Ok(now + v * m);
        }
    }
    if let Ok(v) = s.parse::<i64>() {
        return Ok(v);
    }
    // YYYY-MM-DDTHH:MM[:SS]Z (fndn_prim::time; seconds may be left out)
    if s.ends_with('Z') {
        let full = if s.len() == 17 { format!("{}:00Z", &s[..16]) } else { s.to_string() };
        if let Ok(v) = fndn_prim::time::parse_rfc3339(&full) {
            return Ok(v);
        }
    }
    Err(usage(format!("--until `{s}`: a duration (30m, 2h, 3d, 1w), epoch seconds, or an RFC 3339 UTC time (2026-11-07T06:00:00Z)")))
}

/// do the part's connections resolve? (true when it needs none) — and why not
fn connections_of(cli: &Cli, l: &Located) -> (bool, Vec<String>) {
    if l.part.connections.is_empty() {
        return (true, Vec::new());
    }
    let (Ok(r), Ok(all)) = (resolver(cli), types(cli)) else {
        return (false, vec!["the connections cannot be read here (no AO_HOME)".into()]);
    };
    let mut findings = Vec::new();
    let mut any = false;
    for t in &l.part.connections {
        let Some(ty) = all.get(t) else {
            findings.push(format!("connection type `{t}` is not known"));
            continue;
        };
        let found = r.list(&[ty]);
        if found.is_empty() {
            findings.push(format!("no `{t}` connection is configured (aoex prvd list connections --type {t})"));
            continue;
        }
        for (_, name, _, _) in &found {
            match r.resolve(ty, name) {
                Ok(c) => {
                    let bad: Vec<String> = c.secrets.iter().filter_map(|(f, rf)| rf.probe().err().map(|e| format!("{t}/{name}: secret {f}: {e}"))).collect();
                    if bad.is_empty() {
                        any = true;
                    } else {
                        findings.extend(bad);
                    }
                }
                Err(e) => findings.push(format!("{t}/{name}: {e}")),
            }
        }
    }
    (any, findings)
}

/// is a program on PATH?
fn on_path(prog: &str) -> bool {
    if prog.contains('/') {
        return Path::new(prog).is_file();
    }
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(prog).is_file()))
}

/// THE PROBE (§2.1a): its external components present (the tools on PATH),
/// its connections configured and their secrets readable. Reachability of
/// the system itself is each external contribution's own operation `probe`
/// (`external::probe_operations`), which [`probe`] calls beside this.
pub(crate) fn probe_part(cli: &Cli, l: &Located) -> lc::Probe {
    let mut findings: Vec<String> = l.part.requires.tools.iter().filter(|t| !on_path(t)).map(|t| format!("{t} is not on PATH (a vendor tool the provider calls)")).collect();
    let (ok_conn, mut f) = connections_of(cli, l);
    if !ok_conn {
        findings.append(&mut f);
    }
    lc::Probe { at: lc::now(), ok: findings.is_empty(), findings }
}

fn row(cli: &Cli, st: &lc::Store, l: &Located, needs: Option<&prvd_manifest::ProductLicence>, now: i64) -> Value {
    let rec = st.get(&l.family, &l.part.provider);
    let (configured, _) = connections_of(cli, l);
    // read from an installation, every part found is installed; a checkout
    // (--fleet-root) only shows what is available
    let installed = cli.fleet.is_none();
    let eff = lc::effective(rec, installed, configured, default_of(l), now);
    json!({
        "family": l.family,
        "provider": l.part.provider,
        "title": l.part.title,
        "class": l.part.class,
        "maturity": state_word(l),
        "state": eff.as_str(),
        "decision": rec.and_then(|r| r.decision_now(now)).or(default_of(l)).map(|d| d.as_str()),
        "reason": rec.map(|r| r.reason.clone()).filter(|r| !r.is_empty()),
        "until": rec.and_then(|r| r.until).map(lc::iso),
        "by": rec.map(|r| r.by.clone()).filter(|r| !r.is_empty()),
        "changed": rec.map(|r| r.at).filter(|a| *a > 0).map(lc::iso),
        "probe": rec.and_then(|r| r.probe.as_ref()).map(|p| json!({ "at": lc::iso(p.at), "ok": p.ok, "findings": p.findings })),
        "names": names_of(l),
        "load": if default_of(l).is_some() { "builtin" } else { "external" },
        "tools": l.part.requires.tools,
        "connections": l.part.connections,
        // is a system of it reached from here: a connection of one of its types
        // is configured; null = it names no connection type, so nobody can tell
        "connected": (!l.part.connections.is_empty()).then_some(installed && configured),
        // the licence the vendor's product needs; null = not recorded
        "product_licence": needs,
    })
}

fn state_word(l: &Located) -> String {
    serde_json::to_value(l.part.state).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
}

/// `status [PROVIDER]`: every (provider, family) of the installation — or one
/// family's (`--family`), one provider's — with its state here
pub(crate) fn status(cli: &Cli, provider: Option<&str>, json: bool) -> Result<(), Fail> {
    let (cat, _) = load(cli)?;
    let st = lc::Store::load(&data(cli)).map_err(Fail::from)?;
    let now = lc::now();
    let provs = cat.providers();
    let rows: Vec<Value> = cat
        .parts
        .iter()
        .filter(|l| cli.family.as_deref().is_none_or(|f| l.family == f))
        .filter(|l| provider.is_none_or(|p| l.part.provider == p))
        .map(|l| row(cli, &st, l, provs.get(&l.part.provider).and_then(|p| p.product_licence()), now))
        .collect();
    // what `uninstall` removed: the record says so, no part is left to say more
    let mut rows = rows;
    if cli.fleet.is_none() {
        for r in lc::removal::uninstalled_records(&st) {
            let here = cat.parts.iter().any(|l| l.family == r.family && l.part.provider == r.provider) || cat.parts.iter().any(|l| l.part.provider == r.provider && l.source == prvd_manifest::Source::Shared);
            if here || cli.family.as_deref().is_some_and(|f| r.family != f) || provider.is_some_and(|p| r.provider != p) {
                continue;
            }
            rows.push(json!({
                "family": r.family, "provider": r.provider, "state": lc::Effective::Uninstalled.as_str(), "maturity": "",
                "by": r.by, "changed": lc::iso(r.at), "probe": Value::Null, "names": r.names, "connections": [],
            }));
        }
    }
    if provider.is_some() && rows.is_empty() {
        return Err(not_found(format!("no provider `{}`{}", provider.unwrap_or(""), cli.family.as_deref().map(|f| format!(" in family {f}")).unwrap_or_default())));
    }
    if json {
        return emit(&json!({ "providers": rows }));
    }
    if rows.is_empty() {
        println!("no provider part{}", cli.family.as_deref().map(|f| format!(" in family {f}")).unwrap_or_default());
        return Ok(());
    }
    println!("{:<8} {:<22} {:<11} {:<9} {:<8} why", "family", "provider", "state", "maturity", "probe");
    for r in &rows {
        let s = |k: &str| r[k].as_str().unwrap_or("").to_string();
        let probe = match &r["probe"] {
            Value::Null => "—".to_string(),
            p if p["ok"] == true => "ok".into(),
            _ => "failed".into(),
        };
        let why = match s("state").as_str() {
            "suspended" => format!("{}{}", s("reason"), r["until"].as_str().map(|u| format!(" (until {u})")).unwrap_or_default()),
            "deactivated" => s("reason"),
            "uninstalled" => format!("removed {} by {}", s("changed"), s("by")),
            "degraded" => r["probe"]["findings"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join("; ")).filter(|w| !w.is_empty()).unwrap_or_else(|| format!("no connection of {} is configured — aoex prvd probe says more", r["connections"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")).unwrap_or_default())),
            _ => String::new(),
        };
        println!("{:<8} {:<22} {:<11} {:<9} {:<8} {why}", s("family"), s("provider"), s("state"), s("maturity"), probe);
    }
    Ok(())
}

/// activate · deactivate · suspend · resume
pub(crate) fn change(cli: &Cli, verb: lc::Verb, provider: &str, reason: Option<&str>, until: Option<&str>, json: bool) -> Result<(), Fail> {
    let family = family_of(cli)?;
    let (cat, _) = load(cli)?;
    // a family decides on its own part — or on a shared drop-in that fills one of its points
    let l = part_of(&cat, family, provider).or_else(|e| crate::scope::shared_part_for(&cat, family, provider).ok_or(e))?;
    let now = lc::now();
    // a card passes an empty flag for "not given" (`--until ""`)
    let reason = reason.filter(|r| !r.trim().is_empty());
    let until = until.filter(|u| !u.trim().is_empty());
    let until = until.map(|u| parse_until(u, now)).transpose()?;
    if until.is_some() && verb != lc::Verb::Suspend {
        return Err(usage("--until belongs to suspend"));
    }
    let by = actor();
    // the programs it brings, as they are now: what is activated is what may run
    let programs: Vec<String> = l.part.contributes.iter().filter(|c| c.load == prvd_manifest::Load::External).filter_map(|c| crate::external::program_of(l, c)).map(|(p, _)| p).collect();
    if verb == lc::Verb::Activate && !programs.is_empty() {
        let st = lc::Store::load(&data(cli)).map_err(Fail::from)?;
        let active = st.get(family, &l.part.provider).is_some_and(|r| r.decision_now(now) == Some(lc::Decision::Active));
        // already active, but not with this program: activating it again accepts the new one
        if active && lc::programs::record(&data(cli), family, &l.part.provider, &programs).map_err(Fail::from)? {
            let line = lc::accept(&data(cli), family, &l.part.provider, &by, now).map_err(Fail::from)?;
            if json {
                return emit(&serde_json::to_value(&line).map_err(|e| e.to_string())?);
            }
            println!("{} in {family}: active — {}", l.part.provider, line.reason);
            return Ok(());
        }
    }
    let line = lc::apply(
        &data(cli),
        verb,
        &lc::Change { family, provider: &l.part.provider, default: default_of(l), names: names_of(l), reason: reason.unwrap_or(""), until, by: &by, now },
    )
    .map_err(|m| Fail { code: 4, error: "refused", message: m })?;
    if verb == lc::Verb::Activate && !programs.is_empty() {
        lc::programs::record(&data(cli), family, &l.part.provider, &programs).map_err(Fail::from)?;
    }
    if json {
        return emit(&serde_json::to_value(&line).map_err(|e| e.to_string())?);
    }
    println!(
        "{} in {}: {} → {}{}{}",
        l.part.provider,
        family,
        line.from,
        line.to,
        if line.reason.is_empty() { String::new() } else { format!(" — {}", line.reason) },
        line.until.map(|u| format!(" (until {})", lc::iso(u))).unwrap_or_default()
    );
    Ok(())
}

/// `probe [PROVIDER]`: one provider's part of the family, or every part of
/// it (no provider) — the result stored, a turn audited; exit 1 when one failed
pub(crate) fn probe(cli: &Cli, provider: Option<&str>, json: bool) -> Result<(), Fail> {
    let (cat, _) = load(cli)?;
    let parts: Vec<&Located> = match provider {
        Some(p) => vec![part_of(&cat, family_of(cli)?, p)?],
        None => cat.parts.iter().filter(|l| cli.family.as_deref().is_none_or(|f| l.family == f)).collect(),
    };
    let by = actor();
    let mut out = Vec::new();
    let mut failed = 0;
    for l in parts {
        let mut p = probe_part(cli, l);
        // the operation `probe` of each contribution: is the system reachable
        let (operations, unreachable) = crate::external::probe_operations(cli, l);
        p.findings.extend(unreachable);
        p.ok = p.findings.is_empty();
        failed += usize::from(!p.ok);
        lc::record_probe(&data(cli), &l.family, &l.part.provider, names_of(l), p.clone(), &by).map_err(Fail::from)?;
        out.push(json!({ "family": l.family, "provider": l.part.provider, "ok": p.ok, "findings": p.findings, "operations": operations }));
    }
    if json {
        emit(&json!({ "probes": out }))?;
    } else {
        for r in &out {
            let f: Vec<&str> = r["findings"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
            println!("{:<8} {:<22} {}", r["family"].as_str().unwrap_or(""), r["provider"].as_str().unwrap_or(""), if f.is_empty() { "ok".to_string() } else { format!("FAILED — {}", f.join("; ")) });
            // one provider asked for, or a part with an external contribution: what each operation said
            let ops = r["operations"].as_array().map(Vec::as_slice).unwrap_or_default();
            if provider.is_some() || ops.iter().any(|o| o["load"] != "builtin") {
                for line in crate::external::probe_lines(ops) {
                    println!("{:<8} {:<22}   {line}", "", "");
                }
            }
        }
    }
    if failed > 0 {
        return Err(Fail { code: 1, error: "probe-failed", message: format!("{failed} probe(s) failed") });
    }
    Ok(())
}

/// `admit <NAME>`: may the family use the provider selected by NAME now?
/// Exit 0 yes, 4 refused (suspended, deactivated, or its program changed), the reason on stderr —
/// for hosts that are scripts and cards; the Rust hosts call prvd-lifecycle
pub(crate) fn admit(cli: &Cli, name: &str, json: bool) -> Result<(), Fail> {
    let family = family_of(cli)?;
    match lc::admit_checked(&data(cli), family, name, lc::now()).map_err(Fail::from)? {
        Ok(()) => {
            if json {
                emit(&json!({ "family": family, "name": name, "admitted": true }))?;
            }
            Ok(())
        }
        Err(r) => Err(Fail { code: 4, error: "refused", message: format!("{} {r}", r.id()) }),
    }
}

/// `audit [PROVIDER]`: the lifecycle's transitions, oldest first
pub(crate) fn audit(cli: &Cli, provider: Option<&str>, json: bool) -> Result<(), Fail> {
    let lines = lc::read_audit(&data(cli), provider, cli.family.as_deref());
    if json {
        return emit(&json!({ "audit": lines }));
    }
    if lines.is_empty() {
        println!("no lifecycle transition recorded");
    }
    for l in lines {
        println!(
            "{}  {:<10} {:<8} {:<22} {} → {}{}",
            lc::iso(l.at),
            l.verb,
            l.family,
            l.provider,
            l.from,
            l.to,
            if l.reason.is_empty() { String::new() } else { format!(" — {} ({})", l.reason, l.by) }
        );
    }
    Ok(())
}

/// `parse_until` before `fndn_prim::time` (its calendar was a copy) against
/// the new one over the shared corpus.
#[cfg(test)]
mod civil_differential_parse_until {
    #[allow(unused_imports)]
    use super::*;

    fn legacy_parse_until(s: &str, now: i64) -> Result<i64, Fail> {
        let s = s.trim();
        if let Some((n, unit)) = s.char_indices().last().map(|(i, c)| (&s[..i], c)) {
            let mul = match unit {
                'm' => Some(60),
                'h' => Some(3600),
                'd' => Some(86_400),
                'w' => Some(7 * 86_400),
                _ => None,
            };
            if let (Some(m), Ok(v)) = (mul, n.parse::<i64>()) {
                return Ok(now + v * m);
            }
        }
        if let Ok(v) = s.parse::<i64>() {
            return Ok(v);
        }
        // YYYY-MM-DDTHH:MM[:SS]Z
        let b = s.as_bytes();
        let num = |a: usize, z: usize| s.get(a..z).and_then(|x| x.parse::<i64>().ok());
        if b.len() >= 17 && s.ends_with('Z') && b[4] == b'-' && b[7] == b'-' && b[10] == b'T' {
            if let (Some(y), Some(mo), Some(d), Some(h), Some(mi)) = (num(0, 4), num(5, 7), num(8, 10), num(11, 13), num(14, 16)) {
                let sec = if b.len() >= 20 { num(17, 19).unwrap_or(0) } else { 0 };
                // days from civil (Howard Hinnant)
                let (y2, m2) = if mo <= 2 { (y - 1, mo + 9) } else { (y, mo - 3) };
                let era = y2.div_euclid(400);
                let yoe = y2 - era * 400;
                let doy = (153 * m2 + 2) / 5 + d - 1;
                let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
                let days = era * 146_097 + doe - 719_468;
                return Ok(days * 86_400 + h * 3600 + mi * 60 + sec);
            }
        }
        Err(usage(format!("--until `{s}`: a duration (30m, 2h, 3d, 1w), epoch seconds, or an RFC 3339 UTC time (2026-11-07T06:00:00Z)")))
    }

    #[test]
    fn same_as_before() {
        let mut inputs = fndn_prim::fixtures::rfc3339_texts();
        inputs.extend(["2026-11-07T06:00Z", "30m", "2h", "3d", "1w", "1767225600", "x"].map(String::from));
        fndn_prim::fixtures::assert_reader_divergences("civil", "op/prvd cli life.rs parse_until", &inputs, |s| legacy_parse_until(s, 0).ok(), |s| super::parse_until(s, 0).ok(), &[("malformed", "trailing text"), ("separator", "a space separator")]);
    }
}
