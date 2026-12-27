//! `GCode.cpp:5191-5198`, `:6163-6172`, `:6630-6636`, and
//! `SpiralVase.cpp:73-87`: every non-nop layer feeds the spiral reader, even
//! when spiral filtering is disabled (support-only, apron, empty, or
//! object-only metadata that Native ignores). Inputs are Native-resaved.

use std::fs;

use serde_json::{Value, json};

use super::{compare_slice, spiral_project_resave::native_resave_with_spiral, temp_root};
use crate::runner::{OrcaRunner, repo_root};

fn run_case(label: &str, origin: &str, independent: bool, tower: bool, raft: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("spiral-layer-filter-feed-{label}-"));
    let source =
        fs::read(repo_root().join("tests/parity/arachne-top-wall-split/guider-stock.3mf")).unwrap();
    let support = origin == "plate" || origin == "object";
    let mut edits: Vec<(&str, Value)> = vec![
        (
            "spiral_mode",
            json!(if origin == "project" { "1" } else { "0" }),
        ),
        ("enable_support", json!(if support { "1" } else { "0" })),
        (
            "independent_support_layer_height",
            json!(if independent { "1" } else { "0" }),
        ),
        ("enable_prime_tower", json!(if tower { "1" } else { "0" })),
        ("raft_layers", json!(if raft { "1" } else { "0" })),
    ];
    if support {
        edits.push(("wall_loops", json!("1")));
        edits.push(("sparse_infill_density", json!("0")));
    }
    let spiral = (origin != "project").then_some(origin);
    let saved = native_resave_with_spiral(&runner, &root, &source, &edits, spiral);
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

macro_rules! grid_test {
    ($name:ident, $origin:literal, $ind:literal, $tower:literal, $raft:literal) => {
        #[test]
        fn $name() {
            run_case(
                concat!($origin, "-ind", $ind, "-tw", $tower, "-raft", $raft),
                $origin,
                $ind == "1",
                $tower == "1",
                $raft == "1",
            );
        }
    };
}

grid_test!(
    project_ind0_tw0_raft0_matches_native,
    "project",
    "0",
    "0",
    "0"
);
grid_test!(
    project_ind0_tw0_raft1_matches_native,
    "project",
    "0",
    "0",
    "1"
);
grid_test!(
    project_ind0_tw1_raft0_matches_native,
    "project",
    "0",
    "1",
    "0"
);
grid_test!(
    project_ind0_tw1_raft1_matches_native,
    "project",
    "0",
    "1",
    "1"
);
grid_test!(
    project_ind1_tw0_raft0_matches_native,
    "project",
    "1",
    "0",
    "0"
);
grid_test!(
    project_ind1_tw0_raft1_matches_native,
    "project",
    "1",
    "0",
    "1"
);
grid_test!(
    project_ind1_tw1_raft0_matches_native,
    "project",
    "1",
    "1",
    "0"
);
grid_test!(
    project_ind1_tw1_raft1_matches_native,
    "project",
    "1",
    "1",
    "1"
);
grid_test!(plate_ind0_tw0_raft0_matches_native, "plate", "0", "0", "0");
grid_test!(plate_ind0_tw0_raft1_matches_native, "plate", "0", "0", "1");
grid_test!(plate_ind0_tw1_raft0_matches_native, "plate", "0", "1", "0");
grid_test!(plate_ind0_tw1_raft1_matches_native, "plate", "0", "1", "1");
grid_test!(plate_ind1_tw0_raft0_matches_native, "plate", "1", "0", "0");
grid_test!(plate_ind1_tw0_raft1_matches_native, "plate", "1", "0", "1");
grid_test!(plate_ind1_tw1_raft0_matches_native, "plate", "1", "1", "0");
grid_test!(plate_ind1_tw1_raft1_matches_native, "plate", "1", "1", "1");
grid_test!(
    object_ind0_tw0_raft0_matches_native,
    "object",
    "0",
    "0",
    "0"
);
grid_test!(
    object_ind0_tw0_raft1_matches_native,
    "object",
    "0",
    "0",
    "1"
);
grid_test!(
    object_ind0_tw1_raft0_matches_native,
    "object",
    "0",
    "1",
    "0"
);
grid_test!(
    object_ind0_tw1_raft1_matches_native,
    "object",
    "0",
    "1",
    "1"
);
grid_test!(
    object_ind1_tw0_raft0_matches_native,
    "object",
    "1",
    "0",
    "0"
);
grid_test!(
    object_ind1_tw0_raft1_matches_native,
    "object",
    "1",
    "0",
    "1"
);
grid_test!(
    object_ind1_tw1_raft0_matches_native,
    "object",
    "1",
    "1",
    "0"
);
grid_test!(
    object_ind1_tw1_raft1_matches_native,
    "object",
    "1",
    "1",
    "1"
);
