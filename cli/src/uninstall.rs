//! `aoex prvd uninstall` — THE STATE `uninstalled` (provider-concept §2.1c,
//! D16): a provider's INTERNAL components leave this installation.
//!
//! What can be removed is a DROP-IN — the directory an operator, `add
//! provider` or an installer put under `$AO_HOME/<family>/providers/<p>/`
//! (local: that family's) or `$AO_HOME/prvd/providers/<p>/` (shared): its
//! `provider.yaml`, its `bin/` programs, whatever else lies in it. A part
//! that is BUILT INTO a family's program (`<family>/specs/providers/<p>.yaml`)
//! is never removed alone: the refusal names the family and `aoex uninstall
//! --family`.
//!
//! * a LOCAL provider goes for its family;
//! * a SHARED provider goes only when no installed family still uses it
//!   ([`users_of`]); else the refusal names the users;
//! * what AO runs for it (a container, a VM) is deprovisioned first;
//! * its instance record and its CONNECTIONS STAY unless `--purge true` —
//!   and a connection whose type another installed provider names stays
//!   even then; a secret file is never touched;
//! * the transition is audited per family (`aoex prvd audit`), and the
//!   record of each family reads `uninstalled` in `aoex prvd status`.
//!
//! Right: provider-admin. `--dry-run true` says all of it and changes
//! nothing.

use super::*;
use prvd_lifecycle as lc;
use prvd_manifest::{Instance, InstanceScope, Source};

pub(crate) struct Args<'a> {
    pub provider: &'a str,
    pub purge: bool,
    pub dry_run: bool,
}

fn refused(m: impl Into<String>) -> Fail {
    Fail { code: 4, error: "refused", message: m.into() }
}

/// What one uninstall does, decided before anything is touched.
#[derive(Debug)]
pub(crate) struct Plan {
    pub provider: String,
    /// the family whose tree holds the drop-in (`prvd` for a shared one)
    pub holder: String,
    pub shared: bool,
    /// the drop-in's directory
    pub dir: PathBuf,
    /// the files in it
    pub files: Vec<PathBuf>,
    /// `--purge`: files and directories that go too
    pub purged: Vec<PathBuf>,
    /// what stays, and why
    pub kept: Vec<(String, String)>,
    /// the families whose record turns `uninstalled`, each with its state now
    pub transitions: Vec<(String, String)>,
}

/// THE FAMILIES THAT USE A SHARED PROVIDER (D16 "no installed family still
/// uses it"): an installed family, other than the holder, that
/// * hosts a point one of the part's contributions fills — unless it
///   deactivated the provider for itself — or
/// * decided to use it (`activate`; a suspension still counts), or
/// * records an instance of its own for it
///   (`$AO_HOME/config/<family>/providers/<p>/instance.yaml`).
pub(crate) fn users_of(cat: &Catalogue, st: &lc::Store, home: Option<&Path>, l: &Located, now: i64) -> BTreeSet<String> {
    let p = &l.part.provider;
    let refusing: BTreeSet<String> = lc::removal::refusing_families(st, p, now).into_iter().collect();
    let mut users: BTreeSet<String> = l
        .part
        .contributes
        .iter()
        .filter_map(|c| c.point_ref().ok().map(|r| r.family))
        .filter(|f| cat.families.contains(f) && !refusing.contains(f))
        .collect();
    users.extend(lc::removal::deciding_families(st, p, now).into_iter().filter(|f| cat.families.contains(f)));
    if let Some(home) = home {
        for (scope, family, _, inst) in Instance::all(home) {
            if scope == InstanceScope::Family && inst.is_ok_and(|i| &i.provider == p) {
                users.extend(family.filter(|f| cat.families.contains(f)));
            }
        }
    }
    users.remove(&l.family);
    users
}

fn files_in(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(&d).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).collect()).unwrap_or_default();
        entries.sort();
        for e in entries {
            // a link is a file of the drop-in: it is removed, never followed
            if e.is_dir() && !e.is_symlink() {
                stack.push(e);
            } else {
                out.push(e);
            }
        }
    }
    out.sort();
    out
}

fn connection_files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "yaml" || x == "yml")).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// Decide the uninstall: the drop-in it removes, or why it is refused.
/// `shared_dir`: the shared connections directory; `configured`: does the
/// part's family reach it now (for the state the audit names).
pub(crate) fn plan(home: &Path, shared_dir: &Path, cat: &Catalogue, st: &lc::Store, family: Option<&str>, a: &Args, now: i64) -> Result<Plan, Fail> {
    let p = a.provider;
    let parts: Vec<&Located> = cat.parts.iter().filter(|l| l.part.provider == p).collect();
    if parts.is_empty() {
        let gone = st.records.values().any(|r| r.provider == p && r.uninstalled.is_some());
        return Err(not_found(if gone { format!("provider `{p}` is already uninstalled here (aoex prvd audit --provider {p})") } else { format!("no provider `{p}` is installed here (aoex prvd list)") }));
    }
    let built_in = |l: &Located| refused(format!("PRVD3110E provider {p}: its part in family {f} is built into the family's program — it is not removed alone; `aoex uninstall --family {f}` removes the family with its parts", f = l.family));
    // the part the call means; `asker`: the family giving up a shared provider
    let (target, asker) = match family {
        Some(f) => match parts.iter().find(|l| l.family == f) {
            Some(l) => (*l, None),
            None => match parts.iter().find(|l| l.source == Source::Shared) {
                Some(l) => (*l, Some(f)),
                None => return Err(not_found(format!("family {f} holds no part of provider `{p}` (its parts: {})", parts.iter().map(|l| l.family.as_str()).collect::<Vec<_>>().join(", ")))),
            },
        },
        None => {
            let drop_ins: Vec<&&Located> = parts.iter().filter(|l| l.source != Source::Family).collect();
            match drop_ins.as_slice() {
                [one] => (**one, None),
                [] => return Err(built_in(parts[0])),
                many => {
                    return Err(usage(format!(
                        "provider `{p}` is installed in several places ({}) — name one: --family <family>",
                        many.iter().map(|l| format!("{} in {}", l.source.as_str(), l.family)).collect::<Vec<_>>().join(", ")
                    )))
                }
            }
        }
    };
    if target.source == Source::Family {
        return Err(built_in(target));
    }
    let shared = target.source == Source::Shared;
    let dir = target.path.parent().map(Path::to_path_buf).unwrap_or_default();
    // only ever a drop-in's own directory: …/<family>/providers/<provider>/ of this installation
    let sound = dir.file_name().is_some_and(|n| n == p)
        && dir.parent().and_then(|d| d.file_name()).is_some_and(|n| n == "providers")
        && dir.parent().and_then(|d| d.parent()) == Some(home.join(&target.family).as_path());
    if !sound {
        return Err(Fail::from(format!("{}: not a drop-in directory of this installation — nothing removed", dir.display())));
    }
    if shared {
        let mut users = users_of(cat, st, Some(home), target, now);
        if let Some(f) = asker {
            users.remove(f);
        }
        if !users.is_empty() {
            return Err(refused(format!(
                "PRVD3111E provider {p} is shared and still used by {} — it is not removed; `aoex prvd deactivate --provider {p} --family <family>` ends one family's use",
                users.iter().cloned().collect::<Vec<_>>().join(", ")
            )));
        }
    }
    // the provider's other parts (a family's built-in part, another drop-in) stay:
    // the instance and the connections are theirs too
    let others: Vec<&&Located> = parts.iter().filter(|l| l.path != target.path).collect();
    let mut kept = Vec::new();
    let mut purged = Vec::new();
    let inst_family = (!shared).then_some(target.family.as_str());
    let inst = Instance::find(home, inst_family, p).map_err(Fail::from)?;
    if let (Some((i, _, _)), true) = (&inst, others.is_empty()) {
        if i.form.provisioned() && i.provisioned.is_some() {
            return Err(refused(format!(
                "PRVD3112E provider {p}: AO runs it as a {} ({}) — `aoex prvd deprovision --provider {p}` first",
                i.form.as_str(),
                i.target.as_deref().unwrap_or("no target recorded")
            )));
        }
    }
    // the instance records: a local provider's own, a shared provider's estate one and each family's
    let mut inst_dirs = Vec::new();
    if shared {
        inst_dirs.push(Instance::dir(home, InstanceScope::Estate, None, p));
        for (scope, fam, file, _) in Instance::all(home) {
            if scope == InstanceScope::Family && file.parent().and_then(|d| d.file_name()).is_some_and(|n| n == p) {
                inst_dirs.extend(fam.map(|f| Instance::dir(home, InstanceScope::Family, Some(&f), p)));
            }
        }
    } else {
        inst_dirs.push(Instance::dir(home, InstanceScope::Family, Some(&target.family), p));
    }
    inst_dirs.retain(|d| d.is_dir());
    // the connections of the types only this provider names
    let elsewhere: BTreeSet<&str> = cat.parts.iter().filter(|l| l.path != target.path).flat_map(|l| l.part.connections.iter().map(String::as_str)).collect();
    let mut conn_dirs: Vec<(String, PathBuf)> = Vec::new();
    for t in &target.part.connections {
        if !shared || asker.is_some() {
            let fam = asker.unwrap_or(&target.family);
            conn_dirs.push((t.clone(), home.join("config").join(fam).join("connections").join(t)));
        }
        if shared {
            conn_dirs.push((t.clone(), shared_dir.join(t)));
        }
    }
    let why_not = if !others.is_empty() {
        Some(format!("provider {p} keeps a part in {}", others.iter().map(|l| l.family.as_str()).collect::<Vec<_>>().join(", ")))
    } else if !a.purge {
        Some("kept — `--purge true` removes it".to_string())
    } else {
        None
    };
    for d in inst_dirs {
        match &why_not {
            Some(w) => kept.push((format!("the instance record {}", d.display()), w.clone())),
            None => purged.push(d),
        }
    }
    let mut has_connection = false;
    for (t, d) in conn_dirs {
        let files = connection_files(&d);
        if files.is_empty() {
            continue;
        }
        has_connection = true;
        let what = format!("{} connection(s) of type {t} in {}", files.len(), d.display());
        if let Some(w) = &why_not {
            kept.push((what, w.clone()));
        } else if elsewhere.contains(t.as_str()) {
            kept.push((what, format!("another installed provider names the connection type {t}")));
        } else {
            purged.extend(files);
        }
    }
    if a.purge && !purged.is_empty() {
        kept.push(("the secret files the connections reference".to_string(), "a secret is never removed by AO — remove it where it is kept".to_string()));
    }
    // the records that turn: the holder's, the asker's, and every family's that decided on it
    let mut fams: BTreeSet<String> = [target.family.clone()].into();
    fams.extend(asker.map(str::to_string));
    if others.is_empty() || shared {
        fams.extend(st.records.values().filter(|r| r.provider == p && r.uninstalled.is_none() && !parts.iter().any(|l| l.path != target.path && l.family == r.family)).map(|r| r.family.clone()));
    }
    let configured = target.part.connections.is_empty() || has_connection;
    let transitions = fams
        .into_iter()
        .map(|f| {
            let default = if f == target.family { crate::life::default_of(target) } else { None };
            let from = lc::effective(st.get(&f, p), true, configured, default, now).as_str().to_string();
            (f, from)
        })
        .collect();
    Ok(Plan { provider: p.to_string(), holder: target.family.clone(), shared, files: files_in(&dir), dir, purged, kept, transitions })
}

/// Do what the plan says: the drop-in removed, the purge, the transitions
/// recorded. Returns the audit lines.
pub(crate) fn apply(data: &Path, plan: &Plan, by: &str, now: i64) -> Result<Vec<lc::AuditLine>, String> {
    std::fs::remove_dir_all(&plan.dir).map_err(|e| format!("{}: {e}", plan.dir.display()))?;
    for p in &plan.purged {
        let a_dir = p.is_dir() && !p.is_symlink();
        let r = if a_dir { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
        r.map_err(|e| format!("{}: {e} (the provider's drop-in is removed; this was not)", p.display()))?;
        // a connection type's directory left empty goes with its last connection
        if let Some(d) = p.parent().filter(|d| !a_dir && std::fs::read_dir(d).is_ok_and(|mut r| r.next().is_none())) {
            let _ = std::fs::remove_dir(d);
        }
    }
    let detail = format!(
        "{} drop-in {} removed ({} file(s)); {}",
        if plan.shared { "shared" } else { "local" },
        plan.dir.display(),
        plan.files.len(),
        if plan.purged.is_empty() { "connections and instance kept".to_string() } else { format!("purged {}", plan.purged.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(", ")) }
    );
    let mut lines = Vec::new();
    for (family, from) in &plan.transitions {
        lines.push(lc::removal::uninstalled(data, &lc::removal::Removal { family, provider: &plan.provider, from, detail: &detail, by, now })?);
    }
    Ok(lines)
}

fn actor() -> String {
    ["AO_ACCOUNT", "AO_USER", "USER", "LOGNAME"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_else(|| "unknown".into())
}

/// `uninstall --provider P [--family F] [--purge true] [--dry-run true]`
pub(crate) fn uninstall(cli: &Cli, a: &Args, json: bool) -> Result<(), Fail> {
    if cli.fleet.is_some() {
        return Err(usage("uninstall acts on an installation (--home / AO_HOME), never on a checkout (--fleet-root)"));
    }
    let home = crate::deliver::home_of(cli)?;
    let (cat, _) = load(cli)?;
    let data = lc::data_dir();
    let st = lc::Store::load(&data).map_err(Fail::from)?;
    let now = lc::now();
    let shared_dir = resolver(cli)?.shared;
    let plan = plan(home, &shared_dir, &cat, &st, cli.family.as_deref(), a, now)?;
    let v = |done: bool| {
        json!({
            "provider": plan.provider, "family": plan.holder, "scope": if plan.shared { "shared" } else { "local" },
            "dry_run": a.dry_run, "uninstalled": done, "purge": a.purge,
            "directory": plan.dir.display().to_string(),
            "removed": plan.files.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
            "purged": plan.purged.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
            "kept": plan.kept.iter().map(|(w, y)| json!({ "what": w, "why": y })).collect::<Vec<_>>(),
            "transitions": plan.transitions.iter().map(|(f, from)| json!({ "family": f, "from": from, "to": "uninstalled" })).collect::<Vec<_>>(),
        })
    };
    let say = |head: String, verb: &str| {
        println!("{head}");
        println!("  {verb} {} ({} file(s))", plan.dir.display(), plan.files.len());
        for f in &plan.files {
            println!("    {}", rel(f, &plan.dir));
        }
        for p in &plan.purged {
            println!("  {verb} {}", p.display());
        }
        for (w, y) in &plan.kept {
            println!("  kept: {w} — {y}");
        }
        for (f, from) in &plan.transitions {
            println!("  {} in {f}: {from} → uninstalled", plan.provider);
        }
    };
    if a.dry_run {
        if json {
            return emit(&v(false));
        }
        say(format!("DRY RUN: nothing removed — provider {} ({}, family {}) would be uninstalled", plan.provider, if plan.shared { "shared" } else { "local" }, plan.holder), "would remove");
        return Ok(());
    }
    apply(&data, &plan, &actor(), now).map_err(Fail::from)?;
    if json {
        return emit(&v(true));
    }
    say(format!("provider {} is uninstalled from {} ({})", plan.provider, plan.holder, if plan.shared { "shared" } else { "local" }), "removed");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(p: &Path, text: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    const POINTS: &str = "family: wfen\npoints:\n  - {id: wfen.runner, contract: 1, what: runs one step, external: true}\n";
    const SNAP_POINTS: &str = "family: snap\npoints:\n  - {id: snap.snapshot, contract: 1, what: snapshots, external: true}\n";

    fn external(provider: &str, points: &[&str], connections: &str) -> String {
        let c: String = points.iter().map(|p| format!("  - {{point: {p}, name: {provider}, load: external, exec: {{program: bin/{provider}}}, protocol: 1}}\n")).collect();
        format!("provider: {provider}\ntitle: {provider}\nvendor: V\nwhat: W\nclass: workload\nsubclass: hpc-batch\nversion: 0.1.0\nstate: partial\nlicence: Proprietary\nconnections: {connections}\nrequires: {{protocol: [1]}}\ncontributes:\n{c}")
    }

    fn builtin(provider: &str) -> String {
        format!("provider: {provider}\ntitle: {provider}\nvendor: V\nwhat: W\nclass: workload\nsubclass: hpc-batch\nversion: 1.0.0\nstate: live\nlicence: Proprietary\ncontributes:\n  - {{point: wfen.runner, name: {provider}, load: builtin, crate: wfen-lib-runner-{provider}}}\n")
    }

    struct Estate {
        _d: tempfile::TempDir,
        home: PathBuf,
        data: PathBuf,
    }

    fn estate() -> Estate {
        let d = tempfile::tempdir().unwrap();
        let (home, data) = (d.path().join("appl"), d.path().join("data"));
        write(&home.join("wfen/specs/extension-points.yaml"), POINTS);
        write(&home.join("snap/specs/extension-points.yaml"), SNAP_POINTS);
        write(&home.join("wfen/specs/providers/shell.yaml"), &builtin("shell"));
        std::fs::create_dir_all(&data).unwrap();
        Estate { _d: d, home, data }
    }

    fn planned(e: &Estate, family: Option<&str>, provider: &str, purge: bool) -> Result<Plan, Fail> {
        let cat = prvd_manifest::installed(&e.home);
        let st = lc::Store::load(&e.data).unwrap();
        plan(&e.home, &e.home.join("config/connections"), &cat, &st, family, &Args { provider, purge, dry_run: false }, 1000)
    }

    fn change<'a>(family: &'a str, provider: &'a str) -> lc::Change<'a> {
        lc::Change { family, provider, default: None, names: vec![], reason: "", until: None, by: "op", now: 500 }
    }

    // tests: uninstall
    #[test]
    fn a_built_in_part_is_refused_by_name_with_the_family_uninstall() {
        let e = estate();
        for fam in [None, Some("wfen")] {
            let f = planned(&e, fam, "shell", false).unwrap_err();
            assert_eq!(f.code, 4, "{}", f.message);
            assert!(f.message.contains("PRVD3110E") && f.message.contains("built into the family's program") && f.message.contains("aoex uninstall --family wfen"), "{}", f.message);
        }
        assert_eq!(planned(&e, None, "no-such", false).unwrap_err().code, 3);
        assert_eq!(planned(&e, Some("snap"), "shell", false).unwrap_err().code, 3);
    }

    // tests: uninstall
    #[test]
    fn a_local_drop_in_goes_for_its_family_and_its_connections_stay() {
        let e = estate();
        write(&e.home.join("wfen/providers/acme/provider.yaml"), &external("acme", &["wfen.runner"], "[ssh]"));
        write(&e.home.join("wfen/providers/acme/bin/acme"), "#!/bin/sh\n");
        write(&e.home.join("config/wfen/connections/ssh/batch.yaml"), "host: batch.example.com\n");
        let p = planned(&e, None, "acme", false).unwrap();
        assert_eq!((p.holder.as_str(), p.shared, p.files.len()), ("wfen", false, 2));
        assert!(p.purged.is_empty());
        assert!(p.kept.iter().any(|(w, y)| w.contains("1 connection(s) of type ssh") && y.contains("--purge true")), "{:?}", p.kept);
        assert_eq!(p.transitions, vec![("wfen".to_string(), "configured".to_string())]);
        let lines = apply(&e.data, &p, "admin", 1000).unwrap();
        assert_eq!(lines.len(), 1);
        assert!(!e.home.join("wfen/providers/acme").exists());
        assert!(e.home.join("config/wfen/connections/ssh/batch.yaml").is_file(), "the connection stays");
        assert!(e.home.join("wfen/providers").is_dir() && e.home.join("wfen/specs/providers/shell.yaml").is_file(), "nothing else goes");
        let st = lc::Store::load(&e.data).unwrap();
        assert_eq!(st.get("wfen", "acme").unwrap().uninstalled, Some(1000));
        let f = planned(&e, None, "acme", false).unwrap_err();
        assert!(f.code == 3 && f.message.contains("already uninstalled"), "{}", f.message);
    }

    // tests: uninstall
    #[test]
    fn purge_removes_the_instance_and_the_connections_only_this_provider_names() {
        let e = estate();
        write(&e.home.join("wfen/providers/acme/provider.yaml"), &external("acme", &["wfen.runner"], "[ssh, kubernetes]"));
        // another installed provider names kubernetes: those connections stay even with --purge
        write(&e.home.join("wfen/providers/other/provider.yaml"), &external("other", &["wfen.runner"], "[kubernetes]"));
        write(&e.home.join("config/wfen/connections/ssh/batch.yaml"), "host: batch.example.com\n");
        write(&e.home.join("config/wfen/connections/kubernetes/lab.yaml"), "server: https://k.example.com\n");
        write(&e.home.join("config/wfen/providers/acme/instance.yaml"), "provider: acme\nform: external\nendpoint: https://acme.example.com\n");
        let p = planned(&e, Some("wfen"), "acme", true).unwrap();
        let purged: Vec<String> = p.purged.iter().map(|x| x.strip_prefix(&e.home).unwrap().display().to_string()).collect();
        assert_eq!(purged, vec!["config/wfen/providers/acme", "config/wfen/connections/ssh/batch.yaml"]);
        assert!(p.kept.iter().any(|(w, y)| w.contains("type kubernetes") && y.contains("another installed provider")), "{:?}", p.kept);
        assert!(p.kept.iter().any(|(w, _)| w.contains("secret files")), "{:?}", p.kept);
        apply(&e.data, &p, "admin", 1000).unwrap();
        assert!(!e.home.join("config/wfen/providers/acme").exists() && !e.home.join("config/wfen/connections/ssh").exists());
        assert!(e.home.join("config/wfen/connections/kubernetes/lab.yaml").is_file());
        assert!(e.home.join("wfen/providers/other/provider.yaml").is_file());
    }

    // tests: uninstall
    #[test]
    fn a_shared_provider_goes_only_when_no_installed_family_still_uses_it() {
        let e = estate();
        write(&e.home.join("prvd/providers/acme/provider.yaml"), &external("acme", &["wfen.runner", "snap.snapshot"], "[]"));
        // both hosting families use it
        let f = planned(&e, None, "acme", false).unwrap_err();
        assert!(f.code == 4 && f.message.contains("PRVD3111E") && f.message.contains("still used by snap, wfen"), "{}", f.message);
        // wfen gives it up: snap still uses it, and is named
        let f = planned(&e, Some("wfen"), "acme", false).unwrap_err();
        assert!(f.message.contains("still used by snap") && !f.message.contains("wfen,"), "{}", f.message);
        assert!(e.home.join("prvd/providers/acme/provider.yaml").is_file(), "a refusal removes nothing");
        // snap deactivates it for itself: no other user is left
        lc::apply(&e.data, lc::Verb::Activate, &change("snap", "acme")).unwrap();
        lc::apply(&e.data, lc::Verb::Deactivate, &lc::Change { now: 600, ..change("snap", "acme") }).unwrap();
        let p = planned(&e, Some("wfen"), "acme", false).unwrap();
        assert!(p.shared && p.holder == "prvd");
        let fams: Vec<&str> = p.transitions.iter().map(|(f, _)| f.as_str()).collect();
        assert_eq!(fams, vec!["prvd", "snap", "wfen"], "the holder's, the asker's and the deciding family's record turn");
        assert_eq!(p.transitions[1].1, "deactivated");
        apply(&e.data, &p, "admin", 1000).unwrap();
        assert!(!e.home.join("prvd/providers/acme").exists());
        assert_eq!(lc::read_audit(&e.data, Some("acme"), None).iter().filter(|l| l.verb == "uninstall").count(), 3);
    }

    // tests: uninstall
    #[test]
    fn a_family_that_activated_a_registered_provider_is_its_user() {
        let e = estate();
        // registered by hand: no contribution, so no family hosts a point of it
        write(&e.home.join("prvd/providers/acme/provider.yaml"), "provider: acme\ntitle: Acme\nvendor: V\nwhat: W\nclass: workload\nsubclass: hpc-batch\nversion: 0.1.0\nstate: planned\nlicence: Proprietary\ncontributes: []\ndelivery:\n  external: {}\n");
        lc::apply(&e.data, lc::Verb::Activate, &change("prvd", "acme")).unwrap();
        assert!(planned(&e, None, "acme", false).is_ok(), "the holder's own decision is no other family's use");
        lc::apply(&e.data, lc::Verb::Activate, &change("snap", "acme")).unwrap();
        assert!(planned(&e, None, "acme", false).unwrap_err().message.contains("still used by snap"));
        // a family's own instance record is a use too
        let cat = prvd_manifest::installed(&e.home);
        write(&e.home.join("config/wfen/providers/acme/instance.yaml"), "provider: acme\nform: external\nendpoint: https://acme.example.com\n");
        let st = lc::Store::load(&e.data).unwrap();
        let users = users_of(&cat, &st, Some(&e.home), &cat.parts.iter().find(|l| l.part.provider == "acme").unwrap().clone(), 700);
        assert_eq!(users.into_iter().collect::<Vec<_>>(), vec!["snap".to_string(), "wfen".to_string()]);
    }

    // tests: uninstall
    #[test]
    fn what_ao_runs_for_it_is_deprovisioned_first() {
        let e = estate();
        write(&e.home.join("prvd/providers/acme/provider.yaml"), "provider: acme\ntitle: Acme\nvendor: V\nwhat: W\nclass: workload\nsubclass: hpc-batch\nversion: 0.1.0\nstate: planned\nlicence: Proprietary\ncontributes: []\n");
        write(&e.home.join("config/providers/acme/instance.yaml"), "provider: acme\nform: container\nplatform: podman:///user\ntarget: podman:///user/ao-acme\nprovisioned: {at: '2026-01-01T00:00:00Z', by: op}\n");
        let f = planned(&e, None, "acme", true).unwrap_err();
        assert!(f.code == 4 && f.message.contains("PRVD3112E") && f.message.contains("aoex prvd deprovision --provider acme"), "{}", f.message);
    }
}
