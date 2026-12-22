//! `add provider` — A PROVIDER REGISTERED AT THIS INSTALLATION: an outside
//! system an operator names before any family holds code for it.
//!
//! Two files are written, both in the forms the family reads already:
//!
//! * the shared drop-in `$AO_HOME/prvd/providers/<id>/provider.yaml` — a
//!   manifest part (prvd-manifest `Part::registered`): id, title, vendor,
//!   what, class and subclass, `state: planned`, `delivery: {external: {}}`,
//!   `contributes: []`; `show`, `check`, `status` read it as every drop-in;
//!   added in a family (`--family <family>`, a family's providers table) it
//!   names that family (`added_in: <family>`): the family's table lists it
//!   too — the one record, no copy; family prvd's table lists every one;
//! * its instance `$AO_HOME/config/providers/<id>/instance.yaml` — how the
//!   system is reached: the endpoint, the credentials ONLY by reference.
//!
//! Nothing is activated: a drop-in is inactive until `aoex prvd prvd
//! activate --provider <id>` (the lifecycle's record under
//! `$AO_DATA/state/prvd`). Refused, nothing written: an id that is taken (a
//! shipped provider, a drop-in, an instance), an id that is no provider id,
//! a class or subclass outside the class list, an endpoint that names no
//! host, credentials that are no reference.

use super::*;
use prvd_manifest::{Instance, InstanceScope, Part};

/// The family that holds a shared drop-in (`$AO_HOME/prvd/providers/`): the
/// one its lifecycle is recorded for.
pub(crate) const SHARED_FAMILY: &str = "prvd";

pub(crate) struct AddArgs<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub vendor: &'a str,
    pub class: &'a str,
    pub subclass: Option<&'a str>,
    pub what: &'a str,
    pub endpoint: &'a str,
    pub credentials: Option<&'a str>,
    /// the family it is added in (`--family`): none and prvd = prvd's table only
    pub family: Option<&'a str>,
    pub dry_run: bool,
}

/// What `add provider` writes: the drop-in and the instance, checked.
#[derive(Debug)]
pub(crate) struct Plan {
    pub part: Part,
    pub part_file: PathBuf,
    pub part_text: String,
    pub instance: Instance,
    pub instance_file: PathBuf,
    pub instance_text: String,
}

fn refused(m: impl Into<String>) -> Fail {
    Fail { code: 4, error: "refused", message: m.into() }
}

/// One line of display text: not empty, no line break, no control character.
fn one_line(flag: &str, v: &str) -> Result<String, Fail> {
    let t = v.trim();
    if t.is_empty() || t.chars().any(|c| c.is_control()) {
        return Err(usage(format!("--{flag}: one line of text is required (no line break)")));
    }
    Ok(t.to_string())
}

/// `--credentials`: A REFERENCE — `env:NAME`, `file:/path`,
/// `vault:<connection>/<path>#<field>` (the forms `check secret` reads) —
/// never the secret. The value is never repeated in the refusal.
pub(crate) fn credentials_reference(c: &str) -> Result<String, Fail> {
    let ok = !c.chars().any(|ch| ch.is_whitespace() || ch.is_control())
        && prvd_manifest::instance::is_reference(c)
        && prvd_conn::Reference::parse(c).is_ok();
    if !ok {
        return Err(usage(
            "--credentials: a reference — env:NAME, file:/path (mode 0600) or vault:<connection>/<path>#<field> — never the secret itself (the value given is not repeated here)",
        ));
    }
    Ok(c.to_string())
}

/// The plan of one `add provider`, or why it is refused. Nothing is written.
pub(crate) fn plan(home: &Path, cat: &Catalogue, a: &AddArgs, stamp: prvd_manifest::Stamp) -> Result<Plan, Fail> {
    let id = a.id.trim();
    if !prvd_manifest::is_kebab(id) {
        return Err(usage(format!("--id `{id}`: not a provider id — lowercase kebab, the product's slug (netapp-ontap, sap)")));
    }
    let title = one_line("title", a.title)?;
    let vendor = one_line("vendor", a.vendor)?;
    let what = one_line("what", a.what)?;
    let class = a.class.trim();
    let subclass = a.subclass.map(str::trim).filter(|s| !s.is_empty());
    let mut part = Part::registered(id, &title, &vendor, &what, class, subclass);
    // added in a family's table: that family lists it too (prvd lists every one)
    part.added_in = a.family.map(str::trim).filter(|f| !f.is_empty() && *f != SHARED_FAMILY).map(str::to_string);
    let part_file = home.join(SHARED_FAMILY).join("providers").join(id).join("provider.yaml");
    // the class list and every other rule of a drop-in, as `check` reads it
    let part_text = part.drop_in_text().map_err(Fail::from)?;
    let (back, findings) = Part::load_as(&part_text, &part_file.display().to_string(), Some(id), true);
    if let Some(f) = findings.iter().find(|f| f.level == Level::Error) {
        return Err(usage(f.message.clone()));
    }
    if back.as_ref() != Some(&part) {
        return Err(Fail::from(format!("{id}: the part does not read back as written")));
    }
    let endpoint = a.endpoint.trim();
    if endpoint.is_empty() || endpoint.starts_with('-') || endpoint.chars().any(|c| c.is_whitespace() || c.is_control()) || deliver::host_port(endpoint).is_none() {
        return Err(usage("--endpoint: where the system answers — a URL or host:port (https://sso.example.com, db1.example.com:5432)"));
    }
    let credentials = a.credentials.map(str::trim).filter(|c| !c.is_empty()).map(credentials_reference).transpose()?;
    // the id is free: no shipped provider, no drop-in, no instance
    if let Some(p) = cat.providers().get(id) {
        let l = p.parts[0];
        let how = match l.source {
            prvd_manifest::Source::Family => format!("shipped with family {}", l.family),
            prvd_manifest::Source::Local => format!("a drop-in of family {}", l.family),
            prvd_manifest::Source::Shared => "a shared drop-in".to_string(),
        };
        return Err(refused(format!("provider `{id}` exists — {how} ({}); `aoex prvd show --provider {id}` shows it", l.path.display())));
    }
    if part_file.parent().is_some_and(|d| d.exists()) {
        return Err(refused(format!("provider `{id}` exists — its drop-in directory is there ({})", part_file.parent().unwrap_or(&part_file).display())));
    }
    let instance_file = Instance::file(home, InstanceScope::Estate, None, id);
    if instance_file.exists() {
        return Err(refused(format!("provider `{id}` exists — an instance of that id is recorded ({})", instance_file.display())));
    }
    let mut instance = Instance::new(id, prvd_manifest::Form::External);
    instance.endpoint = Some(endpoint.to_string());
    instance.credentials = credentials;
    instance.changed = Some(stamp);
    let problems = instance.validate();
    if !problems.is_empty() {
        return Err(usage(problems.join("; ")));
    }
    let instance_text = serde_yaml::to_string(&instance).map_err(|e| e.to_string())?;
    Ok(Plan { part, part_file, part_text, instance, instance_file, instance_text })
}

/// Write the plan: the drop-in (atomic, mode 0644), then its instance; the
/// drop-in goes again when the instance cannot be written.
pub(crate) fn write(p: &Plan) -> Result<(), String> {
    let dir = p.part_file.parent().ok_or_else(|| format!("{}: no directory", p.part_file.display()))?;
    let made_here = !dir.exists();
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let undo = |dir: &Path| {
        let _ = std::fs::remove_file(&p.part_file);
        if made_here {
            let _ = std::fs::remove_dir(dir);
        }
    };
    let tmp = dir.join(format!(".provider.yaml.{}", std::process::id()));
    let written = std::fs::write(&tmp, &p.part_text).map_err(|e| format!("{}: {e}", tmp.display())).and_then(|()| std::fs::rename(&tmp, &p.part_file).map_err(|e| format!("{}: {e}", p.part_file.display())));
    if let Err(e) = written {
        let _ = std::fs::remove_file(&tmp);
        undo(dir);
        return Err(e);
    }
    if let Err(e) = p.instance.write(&p.instance_file) {
        undo(dir);
        return Err(e);
    }
    Ok(())
}

/// `add provider --id … --title … --vendor … --class … [--subclass …] --what
/// … --endpoint … [--credentials …] [--dry-run true]`; under `--family
/// <family>` the provider is listed in that family's table too
pub(crate) fn provider(cli: &Cli, a: &AddArgs, json: bool) -> Result<(), Fail> {
    if cli.fleet.is_some() {
        return Err(usage("add provider writes into an installation (--home / AO_HOME), never into a checkout (--fleet-root)"));
    }
    let home = deliver::home_of(cli)?;
    let cat = prvd_manifest::installed(home);
    let p = plan(home, &cat, a, deliver::stamp())?;
    let id = p.part.provider.as_str();
    let activate = format!("aoex prvd activate --provider {id} --family {SHARED_FAMILY}");
    if !a.dry_run {
        write(&p).map_err(Fail::from)?;
        deliver::audit("add provider", id, "", "external", &p.part_file.display().to_string());
    }
    if json {
        return emit(&json!({
            "provider": id,
            "dry_run": a.dry_run,
            "written": !a.dry_run,
            "family": SHARED_FAMILY,
            "scope": "shared",
            "added_in": p.part.added_in,
            "active": false,
            "activate": activate,
            "file": p.part_file.display().to_string(),
            "part": p.part,
            "yaml": p.part_text,
            "instance_file": p.instance_file.display().to_string(),
            "instance": p.instance,
        }));
    }
    let indent = |t: &str| t.lines().map(|l| format!("  {l}\n")).collect::<String>();
    if a.dry_run {
        println!("DRY RUN: nothing written — add provider {id} would write");
        println!("{}:\n{}", p.part_file.display(), indent(&p.part_text));
        println!("{} (how it is reached):\n{}", p.instance_file.display(), indent(&p.instance_text));
        println!("it would be inactive until `{activate}`");
    } else {
        println!("{id}: added — {}", p.part_file.display());
        if let Some(f) = &p.part.added_in {
            println!("  listed in family {f}'s providers too");
        }
        println!("  reached at {}{} — {}", p.instance.endpoint.as_deref().unwrap_or(""), p.instance.credentials.as_deref().map(|c| format!(", credentials by reference {c}")).unwrap_or_else(|| ", no credentials".into()), p.instance_file.display());
        println!("  inactive until `{activate}`");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args<'a>(id: &'a str, class: &'a str, subclass: Option<&'a str>, credentials: Option<&'a str>) -> AddArgs<'a> {
        AddArgs { id, title: "Acme Flow", vendor: "Acme Corp", class, subclass, what: "a workflow manager", endpoint: "https://flow.example.com:8443", credentials, family: None, dry_run: false }
    }

    fn stamp() -> prvd_manifest::Stamp {
        prvd_manifest::Stamp { at: "2026-12-20T10:00:00Z".into(), by: "tester".into() }
    }

    fn plan_in(home: &Path, a: &AddArgs) -> Result<Plan, Fail> {
        plan(home, &prvd_manifest::installed(home), a, stamp())
    }

    // tests: add provider
    #[test]
    fn the_writer_writes_a_drop_in_and_its_instance() {
        let d = tempfile::tempdir().unwrap();
        let h = d.path();
        let p = plan_in(h, &args("acme-flow", "workflow", None, Some("env:ACME_TOKEN"))).map_err(|f| f.message).unwrap();
        assert_eq!(p.part_file, h.join("prvd/providers/acme-flow/provider.yaml"));
        assert_eq!(p.instance_file, h.join("config/providers/acme-flow/instance.yaml"));
        // the plan writes nothing
        assert!(!h.join("prvd").exists() && !h.join("config").exists());
        write(&p).unwrap();
        let text = std::fs::read_to_string(&p.part_file).unwrap();
        assert!(text.contains("provider: acme-flow\n") && text.contains("class: workflow\n") && text.contains("contributes: []\n"), "{text}");
        assert!(!text.lines().any(|l| l.starts_with("endpoint:") || l.starts_with("credentials:")), "the part holds no endpoint and no credentials: {text}");
        let inst = std::fs::read_to_string(&p.instance_file).unwrap();
        assert!(inst.contains("form: external\n") && inst.contains("endpoint: https://flow.example.com:8443\n") && inst.contains("credentials: env:ACME_TOKEN\n"), "{inst}");
        // the installation reads it: a shared drop-in of family prvd, the check clean
        let cat = prvd_manifest::installed(h);
        let provs = cat.providers();
        let l = provs["acme-flow"].parts[0];
        assert_eq!((l.family.as_str(), l.source), ("prvd", prvd_manifest::Source::Shared));
        assert!(cat.check(None).iter().all(|f| f.level != Level::Error), "{:?}", cat.check(None));
        // inactive: no decision without a record
        assert_eq!(life::default_of(l), None);
        // a second add is refused, the first one untouched
        let e = plan_in(h, &args("acme-flow", "workflow", None, None)).unwrap_err();
        assert_eq!(e.code, 4);
        assert!(e.message.contains("provider `acme-flow` exists — a shared drop-in"), "{}", e.message);
        assert_eq!(std::fs::read_to_string(&p.part_file).unwrap(), text);
    }

    // tests: add provider
    #[test]
    fn a_provider_added_in_a_family_names_that_family() {
        let d = tempfile::tempdir().unwrap();
        let h = d.path();
        let in_family = |id, family| plan_in(h, &AddArgs { family, ..args(id, "workflow", None, None) }).map_err(|f| (f.code, f.message));
        let p = in_family("acme-flow", Some("wfen")).unwrap();
        // the shared drop-in, as every added provider — it names the family
        assert_eq!(p.part_file, h.join("prvd/providers/acme-flow/provider.yaml"));
        assert_eq!(p.part.added_in.as_deref(), Some("wfen"));
        assert!(p.part_text.contains("added_in: wfen\n"), "{}", p.part_text);
        write(&p).unwrap();
        let cat = prvd_manifest::installed(h);
        let l = cat.providers()["acme-flow"].parts[0];
        assert_eq!((l.family.as_str(), l.source, l.part.added_in.as_deref()), ("prvd", prvd_manifest::Source::Shared, Some("wfen")));
        assert!(cat.check(None).iter().all(|f| f.level != Level::Error), "{:?}", cat.check(None));
        // no family, and prvd itself: prvd's table only — the key is not written
        for family in [None, Some("prvd"), Some("")] {
            let p = in_family("acme-two", family).unwrap();
            assert_eq!(p.part.added_in, None);
            assert!(!p.part_text.contains("added_in"), "{}", p.part_text);
        }
        // a word that is no family id is refused, nothing written
        let (c, m) = in_family("acme-three", Some("No Family")).unwrap_err();
        assert!(c == 2 && m.contains("added_in: `No Family` is not a family id"), "{m}");
        assert!(!h.join("prvd/providers/acme-three").exists());
    }

    // tests: add provider
    #[test]
    fn an_id_that_is_taken_or_no_id_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let h = d.path();
        let shipped = h.join("wfen/specs/providers/slurm.yaml");
        std::fs::create_dir_all(shipped.parent().unwrap()).unwrap();
        std::fs::write(&shipped, "provider: slurm\ntitle: Slurm\nvendor: SchedMD\nwhat: HPC\nclass: workload\nsubclass: hpc-batch\nversion: 1.0.0\nstate: live\nlicence: MIT\ncontributes:\n  - {point: wfen.runner, name: slurm, load: builtin, crate: c}\n").unwrap();
        let e = plan_in(h, &args("slurm", "workflow", None, None)).unwrap_err();
        assert_eq!(e.code, 4);
        assert!(e.message.contains("shipped with family wfen"), "{}", e.message);
        // an instance of that id recorded, a drop-in directory there
        std::fs::create_dir_all(h.join("config/providers/ghost")).unwrap();
        std::fs::write(h.join("config/providers/ghost/instance.yaml"), "provider: ghost\nform: external\nendpoint: h:1\n").unwrap();
        assert_eq!(plan_in(h, &args("ghost", "workflow", None, None)).unwrap_err().code, 4);
        std::fs::create_dir_all(h.join("prvd/providers/half")).unwrap();
        assert_eq!(plan_in(h, &args("half", "workflow", None, None)).unwrap_err().code, 4);
        for bad in ["", "Acme", "acme_flow", "acme flow", "../x", "-acme", "acme-"] {
            let e = plan_in(h, &args(bad, "workflow", None, None)).unwrap_err();
            assert_eq!(e.code, 2, "{bad}");
            assert!(e.message.contains("not a provider id"), "{bad}: {}", e.message);
        }
        assert!(!h.join("prvd/providers/acme").exists());
    }

    // tests: add provider
    #[test]
    fn a_class_or_subclass_outside_the_class_list_is_refused() {
        let d = tempfile::tempdir().unwrap();
        let h = d.path();
        let msg = |class, sub| plan_in(h, &args("acme", class, sub, None)).map(|_| ()).map_err(|f| (f.code, f.message));
        let (c, m) = msg("no-such-class", None).unwrap_err();
        assert!(c == 2 && m.contains("class `no-such-class` is not a provider class"), "{m}");
        let (c, m) = msg("storage", None).unwrap_err();
        assert!(c == 2 && m.contains("`subclass` is required"), "{m}");
        let (c, m) = msg("storage", Some("no-such")).unwrap_err();
        assert!(c == 2 && m.contains("is not a subclass of `storage`"), "{m}");
        let (c, m) = msg("workflow", Some("object")).unwrap_err();
        assert!(c == 2 && m.contains("class `workflow` has no subclasses"), "{m}");
        msg("storage", Some("object")).unwrap();
        // an empty subclass is "not given" (a card passes every flag)
        msg("workflow", Some("")).unwrap();
        assert!(!h.join("prvd").exists());
    }

    // tests: add provider
    #[test]
    fn credentials_are_a_reference_name_and_a_secret_is_never_repeated() {
        let d = tempfile::tempdir().unwrap();
        let h = d.path();
        for good in ["env:ACME_TOKEN", "file:/etc/ao/secrets/acme.token", "vault:main/kv/acme#token"] {
            let p = plan_in(h, &args("acme", "workflow", None, Some(good))).map_err(|f| f.message).unwrap();
            assert_eq!(p.instance.credentials.as_deref(), Some(good));
        }
        for bad in ["hunter2-secret", "password=hunter2-secret", "env:ACME TOKEN", "env:hunter2-secret", "file:relative/hunter2-secret", "file:/a hunter2-secret", "vault:hunter2-secret", "token hunter2-secret", "safe://hunter2-secret"] {
            let e = plan_in(h, &args("acme", "workflow", None, Some(bad))).unwrap_err();
            assert_eq!(e.code, 2, "{bad}");
            assert!(e.message.contains("never the secret itself") && !e.message.contains("hunter2"), "{bad}: {}", e.message);
        }
        // none given: the system asks for none
        assert_eq!(plan_in(h, &args("acme", "workflow", None, None)).map_err(|f| f.message).unwrap().instance.credentials, None);
        // the endpoint names a host
        let mut a = args("acme", "workflow", None, None);
        for bad in ["", "nohost", "https://", "h:1 x"] {
            a.endpoint = bad;
            assert_eq!(plan_in(h, &a).unwrap_err().code, 2, "{bad}");
        }
        assert!(!h.join("prvd").exists() && !h.join("config").exists());
    }
}
