//! THE FLEET'S PARTS PASS: every `<family>/specs/providers/*.yaml` and
//! `specs/extension-points.yaml` of the fleet checkout — the fleet this
//! repo sits in, above its side of the layout (`AO_FLEET_ROOT` names
//! another) — read, validated and joined with no error. No checkout beside
//! it: nothing to check.

use std::path::PathBuf;

#[test]
fn the_fleet_checkout_passes() {
    let root = std::env::var_os("AO_FLEET_ROOT").map(PathBuf::from).unwrap_or_else(|| {
        // the directory above this checkout's side (op/, cl/, internal/), else
        // the one above the checkout (a flat fleet)
        let up = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let real = std::fs::canonicalize(&up).unwrap_or_else(|_| up.clone());
        let side = real.file_name().and_then(|n| n.to_str()).is_some_and(|n| matches!(n, "op" | "cl" | "internal" | "in"));
        match real.parent() {
            Some(p) if side && p.join("op").is_dir() => p.to_path_buf(),
            _ => up,
        }
    });
    let cat = prvd_manifest::fleet(&root);
    if cat.parts.is_empty() {
        eprintln!("skipped: no provider parts under {} (set AO_FLEET_ROOT)", root.display());
        return;
    }
    // the connection types are ao-prvd's own
    let types: std::collections::BTreeSet<String> = std::fs::read_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../specs/connections"))
        .unwrap()
        .filter_map(|e| e.ok())
        .filter_map(|e| e.path().file_stem().map(|s| s.to_string_lossy().to_string()))
        .collect();
    let errors: Vec<String> = cat.check(Some(&types)).into_iter().filter(|f| f.level == prvd_manifest::Level::Error).map(|f| f.to_string()).collect();
    assert!(errors.is_empty(), "{} part(s) under {}:\n{}", cat.parts.len(), root.display(), errors.join("\n"));
}
