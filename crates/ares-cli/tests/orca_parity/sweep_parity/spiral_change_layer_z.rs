//! `GCode.cpp:8458-8485` + `GCodeWriter.cpp:1156-1173,1279-1295`: a
//! spiral-vase `change_layer` calls `travel_to_z`, which emits nothing when
//! the live writer Z already equals the target layer Z. The input project is
//! rewritten in memory and re-exported by Native (`--export-3mf`), so the
//! sliced archive is Native-resaved.

use std::fs;

use serde_json::json;

use super::{compare_slice, spiral_resave::native_resave, temp_root};
use crate::runner::{OrcaRunner, repo_root};

#[test]
fn x2d_short_load_time_spiral_change_layer_suppresses_redundant_z_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("spiral-change-layer-z-x2d-");
    let source =
        fs::read(repo_root().join(
            "tests/parity/filament-group-flush-context/x2d_pla_short_middle_high_load_time.3mf",
        ))
        .unwrap();
    let saved = native_resave(
        &runner,
        &root,
        &source,
        &[
            ("spiral_mode", json!("1")),
            ("print_sequence", json!("by object")),
        ],
    );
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
