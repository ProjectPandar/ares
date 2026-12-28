use std::fs;

use super::route_harness::{normalize_result_json, parity_fixture, run_ares, run_native};
use crate::runner::OrcaRunner;

fn pair_dirs(name: &str) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = tempfile::Builder::new()
        .prefix(&format!("json-order-{name}-"))
        .tempdir()
        .unwrap();
    let n = dir.path().join("native");
    let a = dir.path().join("ares");
    fs::create_dir_all(&n).unwrap();
    fs::create_dir_all(&a).unwrap();
    (dir, n, a)
}

#[test]
fn custom_gcode_parse_error_precedes_invalid_plate_selection() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (_tmp, n, a) = pair_dirs("gcode-order");
    let gcode =
        br#"{"mode":"SingleExtruder","gcodes":[{"type":"Custom","print_z":0.4,"extruder":1}]}"#;
    fs::write(n.join("g.json"), gcode).unwrap();
    fs::write(a.join("g.json"), gcode).unwrap();
    let project = parity_fixture("belt-placement/by-object.3mf");
    let project_text = project.to_string_lossy();
    let argv = [
        "--debug",
        "0",
        "--load-custom-gcodes",
        "g.json",
        "--slice",
        "2",
        project_text.as_ref(),
    ];
    let native = run_native(&runner, &n, &argv);
    let ares = run_ares(&a, None, &argv);
    assert_eq!(native.code, Some(251), "native: {}", native.stderr);
    assert_eq!(ares.code, native.code, "exit code");
    assert_eq!(ares.stderr, native.stderr, "stderr");
    if native.files.contains_key("result.json") && ares.files.contains_key("result.json") {
        assert_eq!(
            normalize_result_json(&ares.files["result.json"]),
            normalize_result_json(&native.files["result.json"]),
            "result.json"
        );
    }
}

#[test]
fn empty_selected_import_precedes_settings_source_rejection() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (_tmp, n, a) = pair_dirs("settings-order");
    let settings = br#"{"name":"P","from":"project","type":"process"}"#;
    fs::write(n.join("settings.json"), settings).unwrap();
    fs::write(a.join("settings.json"), settings).unwrap();
    let project = parity_fixture("no-move-z-lift/kobra3-file-start-move.3mf");
    let project_text = project.to_string_lossy();
    let argv = [
        "--debug",
        "0",
        "--load-settings",
        "settings.json",
        "--slice",
        "1",
        project_text.as_ref(),
    ];
    let native = run_native(&runner, &n, &argv);
    let ares = run_ares(&a, None, &argv);
    assert_eq!(native.code, Some(250), "native: {}", native.stderr);
    assert_eq!(ares.code, native.code, "exit code");
    assert_eq!(ares.stderr, native.stderr, "stderr");
    if native.files.contains_key("result.json") && ares.files.contains_key("result.json") {
        assert_eq!(
            normalize_result_json(&ares.files["result.json"]),
            normalize_result_json(&native.files["result.json"]),
            "result.json"
        );
    }
}

#[test]
fn load_settings_process_variant_keys_do_not_override_project_variants() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (_tmp, n, a) = pair_dirs("process-variant");
    let process = r#"{
      "name":"P","from":"User","type":"process","inherits":"",
      "filament_self_index":["1","1","1","1","1","1","2","2","2","2","2","2","3","3","3","3","3","3"],
      "filament_extruder_variant":["Direct Drive Standard","Direct Drive High Flow","Direct Drive E3D High Flow","Bowden Standard","Bowden High Flow","Bowden E3D High Flow","Direct Drive Standard","Direct Drive High Flow","Direct Drive E3D High Flow","Bowden Standard","Bowden High Flow","Bowden E3D High Flow","Direct Drive Standard","Direct Drive High Flow","Direct Drive E3D High Flow","Bowden Standard","Bowden High Flow","Bowden E3D High Flow"],
      "print_extruder_id":["1","1","2","2"],
      "print_extruder_variant":["Direct Drive Standard","Direct Drive High Flow","Bowden Standard","Bowden High Flow"],
      "nozzle_volume_type":["Standard","Standard"],
      "filament_map":["1","1","1"],
      "filament_volume_map":["0"]
    }"#;
    fs::write(n.join("process.json"), process).unwrap();
    fs::write(a.join("process.json"), process).unwrap();
    let project = parity_fixture(
        "filament-group-flush-mechanisms/x2d_pla_other_layers_middle_last_custom_order.3mf",
    );
    let project_text = project.to_string_lossy();
    let argv = [
        "--debug",
        "0",
        "--load-settings",
        "process.json",
        "--slice",
        "1",
        project_text.as_ref(),
    ];
    let native = run_native(&runner, &n, &argv);
    let ares = run_ares(&a, None, &argv);
    assert_eq!(native.code, Some(0), "native: {}", native.stderr);
    assert_eq!(ares.code, native.code, "exit code");
    assert_eq!(ares.stderr, native.stderr, "stderr");
    assert_eq!(
        normalize_result_json(&ares.files["result.json"]),
        normalize_result_json(&native.files["result.json"]),
        "result.json"
    );
    let native_gcode = &native.files["plate_1.gcode"];
    let ares_gcode = &ares.files["plate_1.gcode"];
    crate::golden::compare_ordered_bytes_generator_only(native_gcode, ares_gcode).unwrap();
}
