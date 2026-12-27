//! `GCode.cpp:6658` + `Print.cpp:852-855` + `Print.hpp:419-423`: spiral mode
//! gates the first layer on settings-based `Print::has_brim()`, not on
//! whether brim geometry was generated. Inputs are Native-resaved.

use std::fs;

use serde_json::{Value, json};

use super::{compare_slice, spiral_project_resave::native_resave, temp_root};
use crate::runner::{OrcaRunner, repo_root};

fn run_case(label: &str, relative: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("spiral-first-layer-brim-{label}-"));
    let source = fs::read(repo_root().join(relative)).unwrap();
    let edits: &[(&str, Value)] = &[("spiral_mode", json!("1"))];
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

#[test]
fn inner_only_brim_no_hole_first_layer_is_not_spiral_matches_native() {
    run_case(
        "inner-only-no-hole",
        "tests/parity/inner-only-brim/no-hole.3mf",
    );
}

#[test]
fn inner_only_brim_sub_pair_width_first_layer_is_not_spiral_matches_native() {
    run_case(
        "inner-only-sub-pair",
        "tests/parity/inner-only-brim/sub-pair-width.3mf",
    );
}

#[test]
fn brim_consumes_efc_region_polygons_first_layer_is_not_spiral_matches_native() {
    run_case(
        "brim-efc-outline1",
        "tests/parity/brim-consumes-efc-region-polygons/inner-efc0-outline1.3mf",
    );
}

#[test]
fn automatic_inner_brim_ears_first_layer_is_not_spiral_matches_native() {
    run_case(
        "inner-brim-ears-gap",
        "tests/parity/automatic-inner-brim-ears/inner-ear-gap.3mf",
    );
}
