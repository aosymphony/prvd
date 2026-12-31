//! THE OLD-VERSUS-NEW DIFFERENTIAL TESTS (hand-written) of the roots copies this crate carried that moved to
//! `fndn_prim::place`: each runs the copy as it stood and its replacement over the same worlds; they may differ
//! only by the expected divergences of their class (fndn-prim fixtures/expected-divergences.tsv).

use std::path::PathBuf;
use fndn_prim::fixtures::{assert_divergences, place_case, place_cases, place_kind, PlaceCase};
use fndn_prim::place_kit::{TEST, BLANK, roots};

/// `data_dir` before `fndn_prim::place`, over a world.
fn legacy(w: &PlaceCase) -> PathBuf {
    if let Some(d) = w.var("AO_DATA").filter(|v| !v.is_empty()) {
        return PathBuf::from(d);
    }
    let home = w.var("AO_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/appl/ao"));
    if let Some(t) = w.read(&home.join("config/ao.env")) {
        for l in t.lines() {
            if let Some(v) = l.trim().strip_prefix("AO_DATA=") {
                let v = v.trim().trim_matches('"').trim_matches('\'');
                if !v.is_empty() {
                    return PathBuf::from(v);
                }
            }
        }
    }
    PathBuf::from("/dat/ao")
}

#[test]
fn data_dir() {
    // lib/lifecycle/src/lib.rs data_dir: its own ao.env reader (the first line, any quote eaten, no `export`)
    let inputs = place_cases();
    let mut expected: Vec<(String, String)> = Vec::new();
    for l in &inputs {
        let w = place_case(l);
        if legacy(&w) != roots(&w).data() {
            let why = match place_kind(l) {
                "blank" => BLANK,
                "test" => TEST,
                _ => "ao.env read by hand",
            };
            expected.push((l.clone(), why.into()));
        }
    }
    let refs: Vec<(&str, &str)> = expected.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    assert_divergences("roots", "op/prvd lib/lifecycle lib.rs data_dir", &inputs, |l| legacy(&place_case(l)), |l| roots(&place_case(l)).data().to_path_buf(), &refs);
}
