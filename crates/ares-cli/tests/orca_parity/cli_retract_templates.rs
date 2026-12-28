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

const RETRACT_KEYS: [(&str, &str); 19] = [
    ("retraction_length", "0.8"),
    ("z_hop", "0.4"),
    ("z_hop_types", "Slope Lift"),
    ("retract_lift_above", "0"),
    ("retract_lift_below", "0"),
    ("retract_lift_enforce", "All Surfaces"),
    ("retraction_speed", "30"),
    ("deretraction_speed", "0"),
    ("retract_restart_extra", "0"),
    ("retraction_minimum_travel", "2"),
    ("retract_length_toolchange", "10"),
    ("retract_restart_extra_toolchange", "0"),
    ("wipe_distance", "1"),
    ("retract_when_changing_layer", "0"),
    ("wipe", "0"),
    ("retract_before_wipe", "100%"),
    ("retract_after_wipe", "0%"),
    ("long_retractions_when_cut", "0"),
    ("retraction_distances_when_cut", "18"),
];

fn full_retract_fixture(
    label: &str,
    machine: &[(&str, &str)],
    overrides: Option<&[(&str, &str)]>,
) -> (std::path::PathBuf, std::path::PathBuf) {
    let root = tempfile::Builder::new()
        .prefix(&format!("retract-all-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let mut line = String::from("; RET");
    for (key, _) in RETRACT_KEYS {
        line.push_str(&format!(" {{{key}[0]}}"));
    }
    let template = format!("G28\n{line}\nG92 E0");
    let source = fs::read(repo_root().join("tests/parity/orca_cli_ender3.3mf")).unwrap();
    let rewritten = rewrite_project(&source, |name, text| {
        if name != "Metadata/project_settings.config" {
            return text.to_owned();
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        for (key, value) in machine {
            settings[*key] = json!([value]);
        }
        if let Some(overrides) = overrides {
            for (key, value) in overrides {
                settings[format!("filament_{key}")] = json!([value]);
            }
        } else if let Some(object) = settings.as_object_mut() {
            for (key, _) in RETRACT_KEYS {
                object.remove(&format!("filament_{key}"));
            }
        }
        settings["machine_start_gcode"] = json!(template);
        serde_json::to_string(&settings).unwrap()
    });
    let file = root.join("retract.3mf");
    fs::write(&file, rewritten).unwrap();
    (root, file)
}

fn compare_full(label: &str, machine: &[(&str, &str)], overrides: Option<&[(&str, &str)]>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let (root, file) = full_retract_fixture(label, machine, overrides);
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
    let read = |engine: &str| gcode(&root.join(engine).join("cwd"));
    assert!(read("ares") == read("native"), "G-code differs: {root:?}");
    let native_text = String::from_utf8(read("native")).unwrap();
    let witness = native_text
        .lines()
        .find(|line| line.starts_with("; RET "))
        .unwrap_or_else(|| panic!("missing retract witness: {root:?}"));
    let tokens: Vec<&str> = witness.split_whitespace().collect();
    assert_eq!(tokens.len(), RETRACT_KEYS.len() + 2, "{witness} {root:?}");
    assert!(
        tokens[4].parse::<i64>().is_ok(),
        "enum vector is not numeric: {witness} {root:?}"
    );
    assert!(
        tokens[7].parse::<i64>().is_ok(),
        "enum vector is not numeric: {witness} {root:?}"
    );
}

#[test]
fn full_retract_template_falls_back_to_machine_config_for_every_case() {
    let defaults: Vec<(&str, &str)> = RETRACT_KEYS.to_vec();
    let machine_changed: Vec<(&str, &str)> = vec![
        ("retraction_length", "4"),
        ("z_hop", "0.2"),
        ("z_hop_types", "Normal Lift"),
        ("retract_lift_above", "1"),
        ("retract_lift_below", "2"),
        ("retract_lift_enforce", "Top Only"),
        ("retraction_speed", "55"),
        ("deretraction_speed", "10"),
        ("retract_restart_extra", "1"),
        ("retraction_minimum_travel", "5"),
        ("retract_length_toolchange", "12"),
        ("retract_restart_extra_toolchange", "2"),
        ("wipe_distance", "1.5"),
        ("retract_when_changing_layer", "1"),
        ("wipe", "1"),
        ("retract_before_wipe", "50%"),
        ("retract_after_wipe", "20%"),
        ("long_retractions_when_cut", "1"),
        ("retraction_distances_when_cut", "12"),
    ];
    let nil_overrides: Vec<(&str, &str)> =
        RETRACT_KEYS.iter().map(|(key, _)| (*key, "nil")).collect();
    let mixed: Vec<(&str, &str)> = RETRACT_KEYS
        .iter()
        .map(|(key, default)| {
            (
                *key,
                match *key {
                    "retraction_length" => "0.9",
                    "z_hop_types" => "Spiral Lift",
                    "retraction_speed" => "nil",
                    _ => default,
                },
            )
        })
        .collect();
    compare_full("stock", &[], None);
    compare_full("override-default", &[], Some(&defaults));
    compare_full(
        "machine-changed-override-default",
        &machine_changed,
        Some(&defaults),
    );
    compare_full("nil", &[], Some(&nil_overrides));
    compare_full("mixed", &[], Some(&mixed));
}

fn compare_retract_length(label: &str, override_value: Option<&str>, expected_line: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("retract-length-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let source = fs::read(repo_root().join("tests/parity/orca_cli_ender3.3mf")).unwrap();
    let rewritten = rewrite_project(&source, |name, text| {
        if name != "Metadata/project_settings.config" {
            return text.to_owned();
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        settings["machine_start_gcode"] =
            json!("G28\n; RL {retract_length[0]} {retraction_length[0]}\nG92 E0");
        if let Some(value) = override_value {
            settings["filament_retraction_length"] = json!([value]);
        }
        serde_json::to_string(&settings).unwrap()
    });
    let file = root.join("retract.3mf");
    fs::write(&file, rewritten).unwrap();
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
    let read = |engine: &str| gcode(&root.join(engine).join("cwd"));
    assert!(read("ares") == read("native"), "G-code differs: {root:?}");
    let text = String::from_utf8(read("native")).unwrap();
    assert!(
        text.lines().any(|line| line == expected_line),
        "Native witness missing {expected_line:?}: {root:?}"
    );
}

#[test]
fn retract_length_is_set_even_when_default_and_ignores_equal_override() {
    compare_retract_length("default", None, "; RL 4 4");
    compare_retract_length("equal-default", Some("0.8"), "; RL 0.8 4");
}
