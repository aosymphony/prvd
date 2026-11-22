//! Embeds ao-prvd's own connection types (specs/connections/*.yaml) so the
//! binary knows them wherever it runs; an installation's or a checkout's
//! files are read beside them and win.
use std::io::Write;
use std::path::Path;

fn main() {
    // the release this binary was built from (command_spec::release)
    command_spec::release::stamp();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../specs/connections");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "yaml")).collect())
        .unwrap_or_default();
    files.sort();
    let out = Path::new(&std::env::var("OUT_DIR").unwrap()).join("connections.rs");
    let mut f = std::fs::File::create(out).unwrap();
    writeln!(f, "pub const EMBEDDED: &[(&str, &str)] = &[").unwrap();
    for p in files {
        println!("cargo:rerun-if-changed={}", p.display());
        let stem = p.file_stem().unwrap().to_string_lossy().to_string();
        let abs = p.canonicalize().unwrap();
        writeln!(f, "    ({stem:?}, include_str!({:?})),", abs.display().to_string()).unwrap();
    }
    writeln!(f, "];").unwrap();
}
