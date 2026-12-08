use std::{fs, str};

use serde_json::{Map, Value, json};

use super::{banner_normalized, preset_files};
use crate::{
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, application::cli_command, placed_cube, repo_root, stages},
};

const LAYER_HEIGHT: &str = "0.21";

#[test]
fn lowercase_metadata_collision_control_matches_native() {
    compare_case("lowercase", |_| {});
}

#[test]
fn reserved_metadata_collision_matches_native() {
    compare_case("collision", |process| {
        let original_name = process["name"].clone();
        process.insert("name".to_owned(), json!("collision-lower-name"));
        process.insert("NaMe".to_owned(), original_name);
        process.insert("type".to_owned(), json!("machine"));
        process.insert("TyPe".to_owned(), json!("process"));
        process.insert("from".to_owned(), json!("user"));
        process.insert("FrOm".to_owned(), json!("system"));
    });
}

#[test]
fn mixed_case_ordinary_option_does_not_override_lowercase_option() {
    compare_case("mixed-ordinary", |process| {
        process.insert("LaYeR_HeIgHt".to_owned(), json!("0.29"));
    });
}

#[test]
fn repeated_process_name_matches_native() {
    compare_presets("repeated-process-name", |presets| {
        prepend_member(&presets[1], "name", json!("Earlier process"));
    });
}

#[test]
fn repeated_filament_name_matches_native() {
    compare_presets("repeated-filament-name", |presets| {
        prepend_member(&presets[2], "name", json!("Earlier filament"));
    });
}

#[test]
fn repeated_ordinary_option_matches_native() {
    compare_presets("repeated-ordinary-option", |presets| {
        prepend_member(&presets[1], "layer_height", json!("0.22"));
    });
}

#[test]
fn repeated_winning_spelling_matches_native() {
    compare_presets("repeated-winning-spelling", |presets| {
        let path = &presets[1];
        let mut process = read_preset(path);
        let original_name = process.insert("name".to_owned(), json!("Losing spelling"));
        process.insert("NaMe".to_owned(), original_name.unwrap());
        fs::write(path, serde_json::to_vec_pretty(&process).unwrap()).unwrap();
        prepend_member(path, "NaMe", json!("Earlier winning spelling"));
    });
}

fn prepend_member(path: &str, key: &str, value: Value) {
    let original = fs::read_to_string(path).unwrap();
    let body = original.strip_prefix('{').unwrap();
    fs::write(path, format!("{{\n  {}: {value},{body}", json!(key))).unwrap();
}

fn compare_case(label: &str, edit: impl FnOnce(&mut Map<String, Value>)) {
    compare_presets(label, |presets| {
        let path = &presets[1];
        let mut process = read_preset(path);
        edit(&mut process);
        fs::write(path, serde_json::to_vec_pretty(&process).unwrap()).unwrap();
    });
}

fn compare_presets(label: &str, edit: impl FnOnce(&[String])) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let directory = tempfile::Builder::new()
        .prefix(&format!("metadata-collision-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets = preset_files(&directory, "Creality", "Creality Ender-3 0.4 nozzle");
    let mut process = read_preset(&presets[1]);
    process.insert("layer_height".to_owned(), json!(LAYER_HEIGHT));
    fs::write(&presets[1], serde_json::to_vec_pretty(&process).unwrap()).unwrap();
    edit(&presets);
    fs::write(
        directory.join("cube10.stl"),
        placed_cube(&fs::read(repo_root().join("tests/parity/cube10.stl")).unwrap()),
    )
    .unwrap();

    let machine_process = format!("{};{}", presets[0], presets[1]);
    let filaments = presets[2..].join(";");
    let selection = [
        "--load-settings",
        &machine_process,
        "--load-filaments",
        &filaments,
    ];
    let native_dir = directory.join("native-output");
    let ares_dir = directory.join("ares-output");
    fs::create_dir(&native_dir).unwrap();
    fs::create_dir(&ares_dir).unwrap();

    stages::run_live(
        runner.bin(),
        [
            "--slice",
            "0",
            "--arrange",
            "0",
            "--outputdir",
            "native-output",
        ]
        .into_iter()
        .chain(selection)
        .chain(["cube10.stl"])
        .map(str::to_owned),
        stages::Stage::Slice,
        &directory,
    )
    .unwrap_or_else(|error| panic!("Native failed {label}; artifacts {directory:?}: {error}"));
    let native_gcode = fs::read(native_dir.join("plate_1.gcode")).unwrap();
    let native_report = fs::read(native_dir.join("result.json")).unwrap();
    assert_eq!(report_code(&native_report), 0, "artifacts {directory:?}");
    assert_eq!(
        footer(&native_gcode, "layer_height"),
        Some(LAYER_HEIGHT),
        "artifacts {directory:?}"
    );

    let output = cli_command()
        .current_dir(&directory)
        .arg("slice")
        .args(selection)
        .args(["-o", "ares-output/plate_1.gcode", "cube10.stl"])
        .output()
        .unwrap();
    fs::write(directory.join("ares.stdout"), &output.stdout).unwrap();
    fs::write(directory.join("ares.stderr"), &output.stderr).unwrap();
    assert!(
        output.status.success(),
        "Ares rejected {label}, status {}; artifacts {directory:?}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr),
    );

    let ares_gcode = fs::read(ares_dir.join("plate_1.gcode")).unwrap();
    let ares_report = fs::read(ares_dir.join("result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "whole result.json differs for {label}; artifacts {directory:?}"
    );
    assert_eq!(
        banner_normalized(&ares_gcode),
        banner_normalized(&native_gcode),
        "whole G-code differs for {label}; artifacts {directory:?}"
    );
}

fn read_preset(path: &str) -> Map<String, Value> {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn report_code(bytes: &[u8]) -> i64 {
    let report: Value = serde_json::from_slice(bytes).unwrap();
    report["return_code"].as_i64().unwrap()
}

fn footer<'a>(gcode: &'a [u8], key: &str) -> Option<&'a str> {
    let prefix = format!("; {key} = ");
    gcode
        .split(|byte| *byte == b'\n')
        .find_map(|line| line.strip_prefix(prefix.as_bytes()))
        .map(|value| str::from_utf8(value).unwrap())
}
