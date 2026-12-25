//! `create part` — THE SCAFFOLD OF AN EXTERNAL PROVIDER: a manifest part and
//! a program that speaks the provider protocol, in a family's tree or a
//! provider author's directory (`--dir`):
//!
//! * `<dir>/specs/providers/<provider>.yaml` — the part: what it is, its
//!   class, `state: planned`, `requires.protocol: [1]`, one external
//!   contribution to `--point` whose `exec.program` is the program below
//!   (relative to `<dir>`, the part's root);
//! * `<dir>/providers/<provider>/` — the program: `--language python`
//!   (`provider.py` and the helper `ao_provider.py`, standard library only),
//!   `go` (`main.go`, `go.mod` and the helper package `aoprovider/`),
//!   `line` (`provider.sh`: a plain script, exit code and `X_…=` marker lines).
//!
//! The helpers are the SDK's own files (`sdk/python`, `sdk/go`), compiled
//! into the binary. Nothing is overwritten: a file that exists refuses the
//! whole scaffold (exit 4). `--dry-run true` names the files and writes none.

use super::*;
use prvd_manifest::{Contribution, Exec, Licence, Load, Part, Requires, State};

const PY_HELPER: &str = include_str!("../../sdk/python/ao_provider.py");
const GO_HELPER: &str = include_str!("../../sdk/go/aoprovider/provider.go");

pub(crate) struct Args<'a> {
    pub provider: &'a str,
    pub point: &'a str,
    pub title: &'a str,
    pub vendor: &'a str,
    pub what: &'a str,
    pub class: &'a str,
    pub subclass: Option<&'a str>,
    pub operations: &'a [String],
    pub language: &'a str,
    pub dir: &'a Path,
    pub dry_run: bool,
}

/// One file of the scaffold: its path, its text, whether it is a program (mode 0755).
type File = (PathBuf, String, bool);

/// The files of the scaffold, by path, and the part.
pub(crate) fn plan(a: &Args) -> Result<(Part, Vec<File>), Fail> {
    let id = a.provider.trim();
    if !prvd_manifest::is_kebab(id) {
        return Err(usage(format!("--provider `{id}`: not a provider id — lowercase kebab (acme-batch)")));
    }
    prvd_manifest::PointRef::parse(a.point).map_err(|e| usage(format!("--point: {e}")))?;
    let (program, files): (&str, Vec<(&str, String, bool)>) = match a.language {
        "python" => ("provider.py", vec![("provider.py", python_main(id, a), true), ("ao_provider.py", PY_HELPER.to_string(), false)]),
        "go" => (
            "provider",
            vec![
                ("main.go", go_main(id, a), false),
                ("go.mod", format!("module {id}\n\ngo 1.22\n"), false),
                ("aoprovider/provider.go", GO_HELPER.to_string(), false),
            ],
        ),
        "line" => ("provider.sh", vec![("provider.sh", line_main(id, a), true)]),
        l => return Err(usage(format!("--language {l}: python, go or line"))),
    };
    let mut part = Part::registered(id, a.title.trim(), a.vendor.trim(), a.what.trim(), a.class.trim(), a.subclass.map(str::trim).filter(|s| !s.is_empty()));
    part.requires = Requires { protocol: vec![1], ..Requires::default() };
    part.state = State::Planned;
    part.licence = Licence::Proprietary;
    part.contributes = vec![Contribution {
        point: a.point.trim().to_string(),
        name: id.to_string(),
        load: Load::External,
        exec: Some(Exec { program: format!("providers/{id}/{program}"), args: Vec::new() }),
        protocol: Some(if a.language == "line" { serde_yaml::Value::String("line".into()) } else { serde_yaml::Value::Number(1.into()) }),
        operations: a.operations.iter().map(|o| o.trim().to_string()).filter(|o| !o.is_empty()).collect(),
        ..Contribution::default()
    }];
    let part_file = a.dir.join("specs").join("providers").join(format!("{id}.yaml"));
    let body = serde_yaml::to_string(&part).map_err(|e| e.to_string())?;
    let part_text = format!(
        "# The provider {id} — scaffolded by `aoex prvd create part`; its program is providers/{id}/ (the provider protocol, ao-prvd docs/md/prvd.md §5).\n# planned until a real run proves it: then `state: live` and `supports: [\"<product> <version> (tested)\"]`.\n{body}"
    );
    let (back, findings) = Part::load_as(&part_text, &part_file.display().to_string(), Some(id), false);
    if let Some(f) = findings.iter().find(|f| f.level == Level::Error) {
        return Err(usage(f.message.clone()));
    }
    if back.as_ref() != Some(&part) {
        return Err(Fail::from(format!("{id}: the part does not read back as written")));
    }
    let mut out = vec![(part_file, part_text, false)];
    let pdir = a.dir.join("providers").join(id);
    out.extend(files.into_iter().map(|(n, t, x)| (pdir.join(n), t, x)));
    if let Some((p, _, _)) = out.iter().find(|(p, _, _)| p.exists()) {
        return Err(Fail { code: 4, error: "refused", message: format!("{} exists — the scaffold overwrites nothing", p.display()) });
    }
    Ok((part, out))
}

fn ops(a: &Args) -> Vec<String> {
    let o: Vec<String> = a.operations.iter().map(|o| o.trim().to_string()).filter(|o| !o.is_empty()).collect();
    if o.is_empty() { vec!["run".into()] } else { o }
}

fn python_main(id: &str, a: &Args) -> String {
    let ops = ops(a).iter().map(|o| format!("{o:?}")).collect::<Vec<_>>().join(", ");
    format!(
        r#"#!/usr/bin/env python3
"""The provider {id}: {what} — a program of the provider protocol (ao_provider beside it)."""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ao_provider  # noqa: E402

OPERATIONS = [{ops}]


def check(req, out):
    # a connection's logon or ping — never a write; the provider resolves the connection's secrets itself
    out.log("checking %s/%s" % (req["connection"]["type"], req["connection"]["name"]))
    return ao_provider.ok()


def invoke(req, out):
    if req["operation"] not in OPERATIONS:
        return ao_provider.failed("PRVD0002E", "operation %s: one of %s" % (req["operation"], ", ".join(OPERATIONS)))
    out.progress(0, req["operation"])
    # the work at {point}: talk to the system here
    out.progress(100, "done")
    return ao_provider.ok(outputs={{}})


ao_provider.serve(
    describe={{"provider": "{id}", "points": {{"{point}": 1}}, "operations": OPERATIONS}},
    handlers={{"check": check, "invoke": invoke}},
)
"#,
        what = a.what.trim(),
        point = a.point.trim().split('@').next().unwrap_or(""),
    )
}

fn go_main(id: &str, a: &Args) -> String {
    let ops = ops(a).iter().map(|o| format!("{o:?}: true")).collect::<Vec<_>>().join(", ");
    format!(
        r#"// The provider {id}: {what} — a program of the provider protocol (package aoprovider beside it).
// Build: go build -o provider .
package main

import "{id}/aoprovider"

var operations = map[string]bool{{{ops}}}

func main() {{
	aoprovider.Serve(map[string]any{{"provider": "{id}", "points": map[string]int{{"{point}": 1}}}}, aoprovider.Handlers{{
		// a connection's logon or ping — never a write
		"check": func(r *aoprovider.Request, e *aoprovider.Emitter) aoprovider.Answer {{
			e.Log("checking " + r.Connection.Type + "/" + r.Connection.Name)
			return aoprovider.OK(nil)
		}},
		"invoke": func(r *aoprovider.Request, e *aoprovider.Emitter) aoprovider.Answer {{
			if !operations[r.Operation] {{
				return aoprovider.Failed("PRVD0002E", "unknown operation "+r.Operation)
			}}
			e.Progress(0, r.Operation)
			// the work at {point}: talk to the system here
			e.Progress(100, "done")
			return aoprovider.OK(nil)
		}},
	}})
}}
"#,
        what = a.what.trim(),
        point = a.point.trim().split('@').next().unwrap_or(""),
    )
}

fn line_main(id: &str, a: &Args) -> String {
    format!(
        r#"#!/usr/bin/env bash
# The provider {id}: {what} — LINE MODE of the provider protocol: the exit
# code and marker lines (X_JOB=, X_STATUS=, X_OUTCOME=, any X_<KEY>=).
set -euo pipefail
op="${{1:-run}}"
echo "X_JOB={id}-$$"
# the work of operation $op: talk to the system here
echo "X_STATUS=done"
echo "X_OUTCOME=ok"
"#,
        what = a.what.trim()
    )
}

/// `create part …`.
pub(crate) fn part(a: &Args, json: bool) -> Result<(), Fail> {
    let (part, files) = plan(a)?;
    if !a.dry_run {
        for (p, t, exec) in &files {
            if let Some(d) = p.parent() {
                std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
            }
            std::fs::write(p, t).map_err(|e| format!("{}: {e}", p.display()))?;
            if *exec {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).map_err(|e| format!("{}: {e}", p.display()))?;
            }
        }
    }
    let names: Vec<String> = files.iter().map(|(p, _, _)| p.display().to_string()).collect();
    if json {
        return emit(&json!({"provider": part.provider, "language": a.language, "dry_run": a.dry_run, "written": !a.dry_run, "files": names, "part": part}));
    }
    if a.dry_run {
        println!("aoex prvd: PRVD8120I DRY RUN: nothing changed — create part {}: would write {} file(s):", part.provider, names.len());
    } else {
        println!("create part {}: wrote {} file(s):", part.provider, names.len());
    }
    for n in &names {
        println!("  {n}");
    }
    if !a.dry_run {
        println!("next: `aoex prvd check --fleet-root <fleet>` reads the part; `aoex prvd help protocol` says what the program answers");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args<'a>(dir: &'a Path, language: &'a str, ops: &'a [String]) -> Args<'a> {
        Args { provider: "acme-batch", point: "wfen.runner", title: "Acme Batch", vendor: "Acme", what: "a batch scheduler", class: "workload", subclass: Some("hpc-batch"), operations: ops, language, dir, dry_run: false }
    }

    // tests: create part
    #[test]
    fn every_language_scaffolds_a_part_that_reads() {
        let ops = vec!["submit".to_string(), "cancel".to_string()];
        for lang in ["python", "go", "line"] {
            let d = tempfile::tempdir().unwrap();
            part(&args(d.path(), lang, &ops), false).unwrap();
            let text = std::fs::read_to_string(d.path().join("specs/providers/acme-batch.yaml")).unwrap();
            let (p, f) = Part::load_as(&text, "x", Some("acme-batch"), false);
            assert!(f.iter().all(|f| f.level != Level::Error), "{lang}: {f:?}");
            let p = p.unwrap();
            let c = &p.contributes[0];
            assert_eq!((c.load, c.operations.len()), (Load::External, 2));
            let prog = d.path().join(&c.exec.as_ref().unwrap().program);
            if lang != "go" {
                assert!(prog.is_file(), "{lang}: {}", prog.display());
            }
            // a second scaffold overwrites nothing
            assert_eq!(plan(&args(d.path(), lang, &ops)).unwrap_err().code, 4);
        }
        assert_eq!(plan(&args(Path::new("/nonexistent"), "cobol", &[])).unwrap_err().code, 2);
    }

    // tests: create part
    #[test]
    fn the_python_scaffold_answers_the_protocol() {
        let d = tempfile::tempdir().unwrap();
        part(&args(d.path(), "python", &[]), false).unwrap();
        let prog = d.path().join("providers/acme-batch/provider.py").display().to_string();
        let mut req = prvd_protocol::Request::new(prvd_protocol::Verb::Invoke);
        req.point = Some("wfen.runner".into());
        req.operation = Some("run".into());
        let out = prvd_protocol::call(&prog, &[], &req, Some(std::time::Duration::from_secs(30)), std::time::Duration::from_secs(1), |_| {}).unwrap();
        assert_eq!((out.outcome, out.missing_result), (prvd_protocol::Outcome::Ok, false));
        let req = prvd_protocol::Request::new(prvd_protocol::Verb::Describe);
        let out = prvd_protocol::call(&prog, &[], &req, Some(std::time::Duration::from_secs(30)), std::time::Duration::from_secs(1), |_| {}).unwrap();
        let prvd_protocol::Event::Result { data, .. } = out.result else { panic!() };
        assert_eq!(data.unwrap()["provider"], "acme-batch");
        req.validate().unwrap();
    }
}
