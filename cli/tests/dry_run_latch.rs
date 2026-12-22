//! UNDER THE DRY RUN'S LATCH (`AO_DRY_RUN=1`, ao-clap `command_spec::dry_run`)
//! `aoex prvd` never changes anything: a lifecycle change (no dry run of its
//! own) is reported and not run, even told `--dry-run false`; the reads run
//! — `read secret` still hands its secret to the pipe, `check secret`,
//! `audit` and `status` still answer. A scratch installation and AO_DATA,
//! never the live estate.

use std::path::Path;
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_aoex-prvd");

fn write(p: &Path, text: &str, mode: u32) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).unwrap();
}

fn run(data: &Path, latched: bool, args: &[&str]) -> Output {
    let mut c = Command::new(BIN);
    c.args(args).env("AO_DATA", data).env("AO_MODE", "human");
    for v in ["AO_HOME", "AO_OUTPUT", "AO_CONNECTIONS_DIR", "AO_DRY_RUN", "AO_WF_STEP"] {
        c.env_remove(v);
    }
    if latched {
        c.env("AO_DRY_RUN", "1");
    }
    c.output().unwrap()
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn under_the_latch_a_change_is_reported_and_a_read_runs() {
    let d = tempfile::tempdir().unwrap();
    let home = d.path().join("home");
    let data = d.path().join("data");
    write(&home.join("wfen/specs/extension-points.yaml"), "family: wfen\npoints:\n  - {id: wfen.runner, contract: 1, what: runs one step, external: false}\n", 0o644);
    write(
        &home.join("wfen/specs/providers/slurm.yaml"),
        "provider: slurm\ntitle: Slurm\nvendor: SchedMD\nwhat: HPC\nclass: workload\nsubclass: hpc-batch\nversion: 1.0.0\nstate: live\nlicence: Proprietary\ncontributes:\n  - {point: wfen.runner, name: slurm, load: builtin, crate: wfen-lib-runner-slurm}\n",
        0o644,
    );
    let secret = home.join("secrets/db");
    write(&secret, "latch-secret-1\n", 0o600);
    let h = home.to_str().unwrap();
    let file_ref = format!("file:{}", secret.display());
    let state = data.join("state/prvd/lifecycle.json");

    // A CHANGE (no dry run of its own): reported, not run — with the flag
    // not given, given, and given false
    for flag in [&[][..], &["--dry-run", "true"], &["--dry-run", "false"], &["--dry-run=false"]] {
        let call: Vec<&str> = ["--home", h, "suspend", "--family", "wfen", "--reason", "t", "--provider", "slurm"].iter().chain(flag).copied().collect();
        let o = run(&data, true, &call);
        assert!(o.status.success() && out(&o).contains("DRY RUN") && out(&o).contains("it was not run"), "{call:?}: {}{}", out(&o), err(&o));
        assert!(err(&o).contains("PRVD8120I"), "{call:?}: {}", err(&o));
        assert!(!state.exists(), "{call:?}: the lifecycle changed under the latch");
        // A READ: `read secret` hands the secret over (either order), `check
        // secret` and `audit` answer
        for words in [&["read", "secret"][..], &["secret", "read"]] {
            let call: Vec<&str> = ["--home", h].iter().chain(words).chain(&["--secret", file_ref.as_str()]).chain(flag).copied().collect();
            let o = run(&data, true, &call);
            assert!(o.status.success() && out(&o) == "latch-secret-1", "{call:?}: {}{}", out(&o), err(&o));
        }
        let call: Vec<&str> = ["--home", h, "check", "secret", "--secret", &file_ref].iter().chain(flag).copied().collect();
        let o = run(&data, true, &call);
        assert!(o.status.success() && out(&o).contains("ok") && !out(&o).contains("DRY RUN"), "{call:?}: {}{}", out(&o), err(&o));
        let call: Vec<&str> = ["--home", h, "audit"].iter().chain(flag).copied().collect();
        let o = run(&data, true, &call);
        assert!(o.status.success() && out(&o).contains("no lifecycle transition") && !out(&o).contains("DRY RUN"), "{call:?}: {}{}", out(&o), err(&o));
    }
    // a read that fails still fails under the latch
    let o = run(&data, true, &["check", "secret", "--secret", "env:PRVD_LATCH_UNSET_XYZ"]);
    assert!(!o.status.success() && err(&o).contains("PRVD_LATCH_UNSET_XYZ is not set"), "{}", err(&o));

    // NOT latched: the change runs, `--dry-run false` is the real run
    let o = run(&data, false, &["--home", h, "suspend", "--family", "wfen", "--reason", "t", "--provider", "slurm", "--dry-run", "false"]);
    assert!(o.status.success() && out(&o).contains("active → suspended"), "{}{}", out(&o), err(&o));
    assert!(state.exists());
    let o = run(&data, true, &["--home", h, "audit"]);
    assert!(o.status.success() && out(&o).contains("suspend"), "{}{}", out(&o), err(&o));
}
