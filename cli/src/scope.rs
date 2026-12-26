//! THE INSTALL SCOPE AS IT IS HERE (D16): what `aoex prvd list` says of
//! each part beside the scope its manifest declares — where it is installed
//! (`family` built into its family's program · `local` a family's drop-in ·
//! `shared` a drop-in in prvd's tree), its OWNER family and the families
//! USING it — and `aoex prvd share connection`: a family's own connection
//! made the estate's (moved, never copied).

use super::*;
use prvd_lifecycle as lc;
use prvd_manifest::Source;

/// Where a part is installed, who owns it, who uses it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Columns {
    pub installed: &'static str,
    pub owner: String,
    pub users: BTreeSet<String>,
}

/// The owner family of a part: the family that holds it; of a shared
/// drop-in the family it was added in (`added_in`), else prvd.
pub(crate) fn owner_of(l: &Located) -> String {
    match l.source {
        Source::Shared => l.part.added_in.clone().unwrap_or_else(|| l.family.clone()),
        Source::Family | Source::Local => l.family.clone(),
    }
}

/// The columns of one part. `st`, `home`: the installation's decisions and
/// tree (a checkout has neither: the users are the holder and the families
/// whose points the part fills).
pub(crate) fn columns(cat: &Catalogue, st: &lc::Store, home: Option<&Path>, l: &Located, now: i64) -> Columns {
    let mut users = crate::uninstall::users_of(cat, st, home, l, now);
    match l.source {
        // a shared drop-in is used by the families that host its points or
        // decided on it; its holder, prvd, uses nothing
        Source::Shared => users.extend(l.part.added_in.iter().filter(|f| cat.families.contains(*f)).cloned()),
        // a family's own part is used by that family first
        Source::Family | Source::Local => {
            users.insert(l.family.clone());
        }
    }
    Columns { installed: l.source.as_str(), owner: owner_of(l), users }
}

/// The decisions of the installation `list` reads the users from; a
/// checkout, or a store that does not read: none.
/// A SHARED DROP-IN A FAMILY MAY DECIDE ON: it lies in prvd's tree and one
/// of its contributions fills a point the family hosts — so the family
/// activates, suspends or deactivates its own use of it (the record is the
/// family's; `admit` asks by family).
pub(crate) fn shared_part_for<'a>(cat: &'a Catalogue, family: &str, provider: &str) -> Option<&'a Located> {
    cat.parts.iter().find(|l| {
        l.source == Source::Shared
            && (l.part.provider == provider || crate::life::names_of(l).iter().any(|n| n == provider))
            && l.part.contributes.iter().any(|c| c.point_ref().is_ok_and(|r| r.family == family))
    })
}

/// What reads a connection file's secret fields (the file, its text).
pub(crate) type SecretFields<'a> = &'a dyn Fn(&Path, &str) -> Result<BTreeSet<String>, String>;

pub(crate) fn store_of(cli: &Cli) -> lc::Store {
    if cli.fleet.is_some() {
        return lc::Store::default();
    }
    lc::Store::load(&lc::data_dir()).unwrap_or_default()
}

// ── share connection ────────────────────────────────────────────────────

fn refused(m: impl Into<String>) -> Fail {
    Fail { code: 4, error: "refused", message: m.into() }
}

/// The relative `<field>_file` references of a connection's YAML — of its
/// SECRET fields (`secret_fields`, dotted) — that are read from beside the
/// connection: moving the connection would lose them.
pub(crate) fn files_beside(v: &serde_yaml::Value, dir: &Path, secrets: Option<&Path>, secret_fields: &BTreeSet<String>, prefix: &str, out: &mut Vec<String>) {
    let Some(m) = v.as_mapping() else { return };
    for (k, val) in m {
        let Some(k) = k.as_str() else { continue };
        let key = if prefix.is_empty() { k.to_string() } else { format!("{prefix}.{k}") };
        match val {
            serde_yaml::Value::String(s) if key.strip_suffix("_file").is_some_and(|b| secret_fields.contains(b)) && !Path::new(s.trim()).is_absolute() && !s.trim().is_empty() => {
                if prvd_conn::relative_secret_file(Path::new(s.trim()), dir, secrets).starts_with(dir) {
                    out.push(key);
                }
            }
            serde_yaml::Value::Mapping(_) => files_beside(val, dir, secrets, secret_fields, &key, out),
            _ => {}
        }
    }
}

/// What `share connection` does, decided before anything moves.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Move {
    pub from: PathBuf,
    pub to: PathBuf,
}

/// Decide the move of `<type>/<name>` from `family`'s own connections to
/// the shared directory, or why it is refused.
/// `secret_fields(file, text)`: the connection's secret fields by its type
/// (or why the file is no connection of it).
pub(crate) fn plan_share(home: &Path, shared: &Path, secrets: Option<&Path>, family: &str, ty: &str, name: &str, secret_fields: SecretFields) -> Result<Move, Fail> {
    if !prvd_conn::valid_name(ty) || !prvd_conn::valid_name(name) {
        return Err(usage(format!("`{ty}/{name}` is not <type>/<name> (letters, digits, - _ .)")));
    }
    let local = home.join("config").join(family).join("connections").join(ty);
    let find = |dir: &Path| ["yaml", "yml"].iter().map(|x| dir.join(format!("{name}.{x}"))).find(|f| f.is_file());
    let there = find(&shared.join(ty));
    let Some(from) = find(&local) else {
        return Err(not_found(match there {
            Some(t) => format!("family {family} has no connection {ty}/{name} of its own — it is shared already ({})", t.display()),
            None => format!("family {family} has no connection {ty}/{name} of its own ({})", local.display()),
        }));
    };
    if let Some(t) = there {
        return Err(refused(format!("PRVD3120E connection {ty}/{name}: a shared connection of that name exists ({}) — nothing moved", t.display())));
    }
    let text = std::fs::read_to_string(&from).map_err(|e| format!("{}: {e}", from.display()))?;
    let v: serde_yaml::Value = serde_yaml::from_str(&text).map_err(|e| format!("{}: {e}", from.display()))?;
    let mut beside = Vec::new();
    files_beside(&v, &local, secrets, &secret_fields(&from, &text).map_err(Fail::from)?, "", &mut beside);
    if !beside.is_empty() {
        return Err(refused(format!(
            "connection {ty}/{name}: {} names a file beside the family's connection — a moved connection would not find it; name it by an absolute path or put it into the secrets directory (prvd.secrets.dir) first",
            beside.join(", ")
        )));
    }
    let to = shared.join(ty).join(from.file_name().unwrap_or_default());
    Ok(Move { from, to })
}

/// Move the file: a rename; across file systems a private copy renamed
/// into place, then the source removed. One connection is left, never two.
pub(crate) fn do_move(m: &Move) -> Result<(), String> {
    let dir = m.to.parent().ok_or_else(|| format!("{}: no directory", m.to.display()))?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    if std::fs::rename(&m.from, &m.to).is_ok() {
        return Ok(());
    }
    let tmp = dir.join(format!(".{}.{}", m.to.file_name().and_then(|n| n.to_str()).unwrap_or("connection"), std::process::id()));
    std::fs::copy(&m.from, &tmp).map_err(|e| format!("{} → {}: {e}", m.from.display(), tmp.display()))?;
    if let Err(e) = std::fs::rename(&tmp, &m.to) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{}: {e}", m.to.display()));
    }
    std::fs::remove_file(&m.from).map_err(|e| format!("{}: {e} (the shared connection is written; remove the family's by hand)", m.from.display()))
}

/// `share connection --connection <type>/<name> --family <family> [--dry-run true]`
pub(crate) fn share_connection(cli: &Cli, which: &str, dry_run: bool, json: bool) -> Result<(), Fail> {
    let Some((ty, name)) = which.split_once('/') else {
        return Err(usage(format!("`{which}` is not <type>/<name> (sap/PRD)")));
    };
    let Some(family) = cli.family.as_deref() else {
        return Err(usage("whose connection? --family <family> (or `aoex prvd <family> share connection …`)"));
    };
    let home = crate::deliver::home_of(cli)?;
    let all = types(cli)?;
    let Some(conn_type) = all.get(ty) else {
        return Err(not_found(format!("no connection type `{ty}` — `aoex prvd connections types` lists them")));
    };
    let shared = resolver(cli)?.shared;
    // the file read against its type: an inline secret refuses the move by name
    let secret_fields = |file: &Path, text: &str| conn_type.instance(name, file, prvd_conn::ConnScope::Local, text).map(|c| c.secrets.keys().cloned().collect::<BTreeSet<String>>()).map_err(|e| e.to_string());
    let m = plan_share(home, &shared, prvd_conn::secrets_dir().as_deref(), family, ty, name, &secret_fields)?;
    let v = json!({ "connection": which, "family": family, "dry_run": dry_run, "shared": !dry_run, "from": m.from.display().to_string(), "to": m.to.display().to_string() });
    if dry_run {
        if json {
            return emit(&v);
        }
        println!("DRY RUN: nothing moved — connection {which} of family {family} would be shared");
        println!("  would move {} → {}", m.from.display(), m.to.display());
        return Ok(());
    }
    do_move(&m).map_err(Fail::from)?;
    crate::deliver::audit("share connection", which, &format!("local ({family})"), "shared", &m.to.display().to_string());
    if json {
        return emit(&v);
    }
    println!("connection {which} of family {family} is shared: moved to {}", m.to.display());
    println!("  every family resolves it now; {family} has no connection of that name of its own");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(names: &'static [&'static str]) -> impl Fn(&Path, &str) -> Result<BTreeSet<String>, String> {
        move |_, _| Ok(names.iter().map(|n| n.to_string()).collect())
    }

    fn write(p: &Path, text: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    // tests: share connection
    #[test]
    fn a_familys_connection_is_moved_to_the_shared_tree_never_copied() {
        let d = tempfile::tempdir().unwrap();
        let home = d.path();
        let shared = home.join("config/connections");
        write(&home.join("config/wfen/connections/ssh/batch.yaml"), "host: batch.example.com\nkey_file: /appl/ao/secrets/ssh/batch.key\n");
        let m = plan_share(home, &shared, None, "wfen", "ssh", "batch", &fields(&[])).unwrap();
        assert_eq!(m, Move { from: home.join("config/wfen/connections/ssh/batch.yaml"), to: shared.join("ssh/batch.yaml") });
        assert!(m.from.is_file() && !m.to.exists(), "the plan moves nothing");
        do_move(&m).unwrap();
        assert!(!m.from.exists() && std::fs::read_to_string(&m.to).unwrap().contains("batch.example.com"));
        // again: the family has none of its own now — it is shared already
        let f = plan_share(home, &shared, None, "wfen", "ssh", "batch", &fields(&[])).unwrap_err();
        assert!(f.code == 3 && f.message.contains("shared already"), "{}", f.message);
    }

    // tests: share connection
    #[test]
    fn a_same_named_shared_connection_refuses_the_move() {
        let d = tempfile::tempdir().unwrap();
        let home = d.path();
        let shared = home.join("config/connections");
        write(&home.join("config/wfen/connections/ssh/batch.yaml"), "host: mine.example.com\n");
        write(&shared.join("ssh/batch.yml"), "host: theirs.example.com\n");
        let f = plan_share(home, &shared, None, "wfen", "ssh", "batch", &fields(&[])).unwrap_err();
        assert!(f.code == 4 && f.message.contains("PRVD3120E") && f.message.contains("nothing moved"), "{}", f.message);
        assert!(home.join("config/wfen/connections/ssh/batch.yaml").is_file());
        assert_eq!(plan_share(home, &shared, None, "wfen", "ssh", "none", &fields(&[])).unwrap_err().code, 3);
        assert_eq!(plan_share(home, &shared, None, "wfen", "ssh", "../batch", &fields(&[])).unwrap_err().code, 2);
    }

    // tests: share connection
    #[test]
    fn a_secret_file_beside_the_familys_connection_refuses_the_move() {
        let d = tempfile::tempdir().unwrap();
        let home = d.path();
        let shared = home.join("config/connections");
        let secrets = home.join("secrets");
        write(&home.join("config/wfen/connections/sap/PRD.yaml"), "rfc: {ashost: sap.example.com}\npassword_file: PRD.password\n");
        write(&home.join("config/wfen/connections/sap/PRD.password"), "x\n");
        let f = plan_share(home, &shared, Some(&secrets), "wfen", "sap", "PRD", &fields(&["password"])).unwrap_err();
        assert!(f.code == 4 && f.message.contains("password_file") && f.message.contains("prvd.secrets.dir"), "{}", f.message);
        // the same file in the secrets directory is found from every place
        std::fs::remove_file(home.join("config/wfen/connections/sap/PRD.password")).unwrap();
        write(&secrets.join("PRD.password"), "x\n");
        assert!(plan_share(home, &shared, Some(&secrets), "wfen", "sap", "PRD", &fields(&["password"])).is_ok());
        // a relative file of a field that is no secret (ssh's known_hosts_file) is not AO's to judge
        write(&home.join("config/wfen/connections/ssh/batch.yaml"), "host: h\nknown_hosts_file: known_hosts\n");
        write(&home.join("config/wfen/connections/ssh/known_hosts"), "h key\n");
        assert!(plan_share(home, &shared, Some(&secrets), "wfen", "ssh", "batch", &fields(&[])).is_ok());
    }

    const POINTS: &str = "family: wfen\npoints:\n  - {id: wfen.runner, contract: 1, what: runs one step, external: true}\n";

    // tests: list
    #[test]
    fn the_columns_say_where_a_part_is_installed_who_owns_it_and_who_uses_it() {
        let d = tempfile::tempdir().unwrap();
        let home = d.path();
        write(&home.join("wfen/specs/extension-points.yaml"), POINTS);
        write(&home.join("snap/specs/extension-points.yaml"), "family: snap\npoints:\n  - {id: snap.snapshot, contract: 1, what: snapshots, external: false}\n");
        let part = |p: &str, extra: &str| format!("provider: {p}\ntitle: {p}\nvendor: V\nwhat: W\nclass: workload\nsubclass: hpc-batch\nversion: 0.1.0\nstate: partial\nlicence: Proprietary\n{extra}contributes:\n  - {{point: wfen.runner, name: {p}, load: builtin, crate: x-{p}}}\n");
        write(&home.join("snap/specs/providers/built.yaml"), &part("built", ""));
        write(&home.join("snap/providers/mine/provider.yaml"), &part("mine", ""));
        write(&home.join("prvd/providers/ours/provider.yaml"), &part("ours", "added_in: snap\n"));
        let cat = prvd_manifest::installed(home);
        let st = lc::Store::default();
        let col = |p: &str| columns(&cat, &st, Some(home), cat.parts.iter().find(|l| l.part.provider == p).unwrap(), 0);
        let users = |c: &Columns| c.users.iter().cloned().collect::<Vec<_>>().join(",");
        let c = col("built");
        assert_eq!((c.installed, c.owner.as_str(), users(&c).as_str()), ("family", "snap", "snap,wfen"));
        let c = col("mine");
        assert_eq!((c.installed, c.owner.as_str(), users(&c).as_str()), ("local", "snap", "snap,wfen"));
        let c = col("ours");
        assert_eq!((c.installed, c.owner.as_str(), users(&c).as_str()), ("shared", "snap", "snap,wfen"));
    }
}
