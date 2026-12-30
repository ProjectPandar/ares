//! `GCode.cpp:10838-10896,11062,11348` + `GCodeWriter.cpp:901-932,936-980`:
//! a spiral-vase print performs the toolchange lazy lift immediately
//! (`m_spiral_vase != nullptr`), then the custom change-filament retract
//! eagerly lifts again from the raised writer Z. The input projects are
//! rewritten in memory and re-exported by Native (`--export-3mf`), so the
//! sliced archive is Native-resaved.

use std::fs;

use serde_json::{Value, json};

use super::{compare_refusal, compare_slice, spiral_resave::native_resave, temp_root};
use crate::runner::{OrcaRunner, repo_root};

fn run_case(label: &str, relative: &str, edits: &[(&str, Value)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("spiral-double-lift-{label}-"));
    let source = fs::read(repo_root().join(relative)).unwrap();
    let saved = native_resave(&runner, &root, &source, edits);
    let input = root.join("input.3mf");
    fs::write(&input, saved).unwrap();
    let argv = [
        "--debug".into(),
        "0".into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    compare_slice(&runner, &root, &argv);
}

fn run_refusal_case(label: &str, relative: &str, edits: &[(&str, Value)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("spiral-double-lift-{label}-"));
    let source = fs::read(repo_root().join(relative)).unwrap();
    let saved = native_resave(&runner, &root, &source, edits);
    let input = root.join("input.3mf");
    fs::write(&input, saved).unwrap();
    let argv = [
        "--debug".into(),
        "0".into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    // 2.5.5 Print.cpp:2458 refuses spiral mode for multi-material objects (205).
    compare_refusal(&runner, &root, &argv, 205);
}

fn spiral_by_object() -> Vec<(&'static str, Value)> {
    vec![
        ("spiral_mode", json!("1")),
        ("print_sequence", json!("by object")),
    ]
}

#[test]
fn seamgap_spiral_by_object_double_lift_matches_native() {
    run_case(
        "seamgap-auto",
        "tests/parity/saved-seam-painted/seamgap.3mf",
        &spiral_by_object(),
    );
}

#[test]
fn seamgap_spiral_by_object_spiral_hop_double_lift_matches_native() {
    let mut edits = spiral_by_object();
    edits.push(("z_hop_types", json!(["Spiral Lift", "Spiral Lift"])));
    run_case(
        "seamgap-spiral-hop",
        "tests/parity/saved-seam-painted/seamgap.3mf",
        &edits,
    );
}

#[test]
fn exclude_outline_jitter_spiral_by_layer_double_lift_matches_native() {
    run_refusal_case(
        "exclude-outline-jitter",
        "tests/parity/validation/exclude-outline-jitter.3mf",
        &[
            ("spiral_mode", json!("1")),
            ("print_sequence", json!("by layer")),
        ],
    );
}

#[test]
fn belt_independent_heads_spiral_by_object_double_lift_matches_native() {
    run_case(
        "belt-independent-heads",
        "tests/parity/belt-placement/independent-heads-standard.3mf",
        &spiral_by_object(),
    );
}

#[test]
fn role_legacy_spiral_by_object_double_lift_matches_native() {
    run_case(
        "role-legacy",
        "tests/parity/role-wrapping-template-filament/role-legacy.3mf",
        &spiral_by_object(),
    );
}

#[test]
fn x2d_no_tower_spiral_by_object_double_lift_matches_native() {
    run_case(
        "x2d-no-tower",
        "tests/parity/no-tower-timelapse-gate/x2d-no-tower-farthest-disabled.3mf",
        &spiral_by_object(),
    );
}
