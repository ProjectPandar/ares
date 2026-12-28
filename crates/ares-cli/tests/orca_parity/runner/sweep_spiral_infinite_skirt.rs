#![cfg(target_os = "linux")]

//! `Print::has_infinite_skirt()` (`Print.cpp:833-842`) and `GCode::process_layer`
//! (`GCode.cpp:6659`): `draft_shield = enabled` disables spiral vase body layers only
//! when `skirt_loops > 0` (spec: docs/architecture/spiral-vase-infinite-skirt-gate.md).

use std::{ffi::OsString, fs, path::Path};

use super::{OrcaRunner, sweep_cli_support::compare_cli};

fn run_spiral_draft_case(prefix: &str, skirt_loops: u32) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let parity = super::repo_root().join("tests/parity");
    let profiles = parity.join("direct-stl-process-compatibility");
    let mut process: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(profiles.join("process.json")).unwrap()).unwrap();
    let map = process.as_object_mut().unwrap();
    map.insert("brim_type".into(), serde_json::json!("no_brim"));
    map.insert("enable_prime_tower".into(), serde_json::json!("0"));
    map.insert("spiral_mode".into(), serde_json::json!("1"));
    map.insert("wall_loops".into(), serde_json::json!("1"));
    map.insert("top_shell_layers".into(), serde_json::json!("0"));
    map.insert("sparse_infill_density".into(), serde_json::json!("0%"));
    map.insert("draft_shield".into(), serde_json::json!("enabled"));
    map.insert(
        "skirt_loops".into(),
        serde_json::json!(skirt_loops.to_string()),
    );
    map.insert("skirt_height".into(), serde_json::json!("2"));
    map.insert("travel_speed_z".into(), serde_json::json!("0"));
    map.insert(
        "initial_layer_travel_speed".into(),
        serde_json::json!("250"),
    );
    map.insert("travel_speed".into(), serde_json::json!("250"));
    map.insert("gcode_comments".into(), serde_json::json!("0"));
    let process_path = root.join("process.json");
    fs::write(
        &process_path,
        serde_json::to_string_pretty(&process).unwrap(),
    )
    .unwrap();

    let argv: Vec<OsString> = vec![
        "--outputdir".into(),
        "out".into(),
        "--slice".into(),
        "0".into(),
        "--load-settings".into(),
        format!(
            "{};{}",
            profiles.join("machine.json").display(),
            process_path.display()
        )
        .into(),
        "--load-filaments".into(),
        profiles.join("filament.json").into_os_string(),
        parity.join("cube10.stl").into_os_string(),
    ];
    compare_cli(Path::new(&root), &argv, &runner);
}

#[test]
fn spiral_vase_with_draft_shield_and_zero_skirt_loops_matches_native() {
    run_spiral_draft_case("sweep-spiral-draft-loops0-", 0);
}

#[test]
fn spiral_vase_with_draft_shield_and_one_skirt_loop_matches_native() {
    run_spiral_draft_case("sweep-spiral-draft-loops1-", 1);
}
