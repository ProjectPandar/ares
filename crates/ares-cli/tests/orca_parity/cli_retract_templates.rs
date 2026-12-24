#![cfg(target_os = "linux")]
//! `PrintConfig.cpp:12356-12390`, `PrintApply.cpp:317`: override equality filter.

use std::{ffi::OsString, fs};

use serde_json::{Value, json};

use crate::{
    OrcaRunner, artifacts,
    case_support::{
        cli_compatible_expression_group::stage_installed_cli,
        cli_no_check::{gcode, inventory, run},
        export_3mf_sliced_rejection::rewrite_project,
    },
    native_wall_clock::result_comparison_bytes,
    runner::repo_root,
};

fn fixture(label: &str, override_values: [&str; 5]) -> (std::path::PathBuf, std::path::PathBuf) {
    let root = tempfile::Builder::new()
        .prefix(&format!("retract-template-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let template = "G28\nM104 S[nozzle_temperature_initial_layer]\nM109 S[nozzle_temperature_initial_layer]\n; PH {retraction_length[0]} {retraction_speed[0]} {z_hop[0]} {wipe_distance[0]} {retraction_minimum_travel[0]}\nG92 E0";
    let source = fs::read(repo_root().join("tests/parity/orca_cli_ender3.3mf")).unwrap();
    let rewritten = rewrite_project(&source, |name, text| {
        if name != "Metadata/project_settings.config" {
            return text.to_owned();
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        for (key, value) in [
            ("retraction_length", "4"),
            ("retraction_speed", "55"),
            ("z_hop", "0.2"),
            ("wipe_distance", "1.5"),
            ("retraction_minimum_travel", "5"),
        ] {
            settings[key] = json!([value]);
        }
        for (key, value) in [
            ("filament_retraction_length", override_values[0]),
            ("filament_retraction_speed", override_values[1]),
            ("filament_z_hop", override_values[2]),
            ("filament_wipe_distance", override_values[3]),
            ("filament_retraction_minimum_travel", override_values[4]),
        ] {
            settings[key] = json!([value]);
        }
        settings["machine_start_gcode"] = json!(template);
        serde_json::to_string(&settings).unwrap()
    });
    let file = root.join("retract.3mf");
    fs::write(&file, rewritten).unwrap();
    (root, file)
}

fn compare(label: &str, override_values: [&str; 5], expected_line: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (root, file) = fixture(label, override_values);
    let argv: Vec<OsString> = [
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        file.into_os_string(),
    ]
    .to_vec();
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    let ares = run(&stage_installed_cli(&root), &root, "ares", &argv);
    assert_eq!(ares, native, "{root:?}");
    let observe = |engine: &str| {
        let cwd = root.join(engine).join("cwd");
        let report = fs::read(cwd.join("out/result.json")).unwrap();
        let mut files = inventory(&cwd);
        files.retain(|name| name != "00000.log");
        (files, result_comparison_bytes(&report))
    };
    assert_eq!(observe("ares"), observe("native"), "{root:?}");
    let read = |engine: &str| gcode(&root.join(engine).join("cwd"));
    assert!(read("ares") == read("native"), "G-code differs: {root:?}");
    assert!(
        String::from_utf8(read("native"))
            .unwrap()
            .lines()
            .any(|line| line == expected_line),
        "Native witness missing {expected_line:?}: {root:?}"
    );
}

#[test]
fn default_valued_filament_overrides_stay_out_of_templates() {
    compare(
        "default",
        ["0.8", "30", "0.4", "1", "2"],
        "; PH 4 55 0.2 1.5 5",
    );
}

#[test]
fn changed_filament_overrides_reach_templates() {
    compare(
        "changed",
        ["0.9", "31", "0.5", "1.1", "2.1"],
        "; PH 0.9 31 0.5 1.1 2.1",
    );
}
