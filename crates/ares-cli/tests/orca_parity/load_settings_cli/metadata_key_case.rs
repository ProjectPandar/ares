use std::{fs, path::Path, str};

use serde_json::{Map, Value, json};

use super::{banner_normalized, preset_files};
use crate::runner::{OrcaRunner, application::cli_command, placed_cube, repo_root, stages};

const LAYER_HEIGHT: &str = "0.21";
const AUTHORED_FILAMENT_ID: &str = "metaCASE";

#[test]
fn lowercase_process_metadata_matches_native() {
    compare_case("lowercase-process", None, |_, _| {});
}

#[test]
fn mixed_case_process_name_matches_native() {
    compare_case("mixed-name", None, |process, _| {
        respell(process, "name", "NaMe");
    });
}

#[test]
fn mixed_case_process_type_matches_native() {
    compare_case("mixed-type", None, |process, _| {
        respell(process, "type", "TyPe");
    });
}

#[test]
fn lowercase_filament_id_matches_native() {
    compare_case(
        "lowercase-filament-id",
        Some(AUTHORED_FILAMENT_ID),
        |_, _| {},
    );
}

#[test]
fn mixed_case_filament_id_matches_native() {
    compare_case(
        "mixed-filament-id",
        Some(AUTHORED_FILAMENT_ID),
        |_, filament| {
            respell(filament, "filament_id", "FiLaMeNt_Id");
        },
    );
}

#[test]
fn mixed_case_option_does_not_override_lowercase_layer_height() {
    compare_case("mixed-ordinary-option", None, |process, _| {
        // Config.cpp:982–986 passes the original spelling to option lookup.
        process.insert("LaYeR_HeIgHt".to_owned(), json!("0.29"));
    });
}

fn respell(fields: &mut Map<String, Value>, original: &str, spelling: &str) {
    let value = fields.remove(original).unwrap();
    assert!(fields.insert(spelling.to_owned(), value).is_none());
}

fn read_preset(path: &str) -> Map<String, Value> {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn compare_case(
    label: &str,
    filament_id: Option<&str>,
    edit: impl FnOnce(&mut Map<String, Value>, &mut Map<String, Value>),
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let directory = tempfile::Builder::new()
        .prefix(&format!("metadata-key-case-{label}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets = preset_files(&directory, "Creality", "Creality Ender-3 0.4 nozzle");
    let mut process = read_preset(&presets[1]);
    process.insert("layer_height".to_owned(), json!(LAYER_HEIGHT));
    let mut filament = read_preset(&presets[2]);
    if let Some(id) = filament_id {
        filament.insert("filament_id".to_owned(), json!(id));
    }
    let authored_id = filament["filament_id"].as_str().unwrap().to_owned();
    assert!(!authored_id.is_empty());
    edit(&mut process, &mut filament);
    for (path, fields) in [(&presets[1], process), (&presets[2], filament)] {
        fs::write(path, serde_json::to_vec_pretty(&fields).unwrap()).unwrap();
    }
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
    let native = fs::read(native_dir.join("plate_1.gcode")).unwrap();
    let native_code = report_code(&native_dir);
    assert_eq!(native_code, 0, "artifacts {directory:?}");
    assert_eq!(
        footer(&native, "layer_height"),
        Some(LAYER_HEIGHT),
        "artifacts {directory:?}"
    );
    assert_eq!(
        footer(&native, "filament_ids"),
        Some(authored_id.as_str()),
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
    assert_eq!(
        report_code(&ares_dir),
        native_code,
        "artifacts {directory:?}"
    );
    let ares = fs::read(ares_dir.join("plate_1.gcode")).unwrap();
    assert!(
        banner_normalized(&native) == banner_normalized(&ares),
        "ordered G-code differs for {label}: layer_height Native {:?}, Ares {:?}; \
         filament_ids Native {:?}, Ares {:?}; artifacts {directory:?}",
        footer(&native, "layer_height"),
        footer(&ares, "layer_height"),
        footer(&native, "filament_ids"),
        footer(&ares, "filament_ids"),
    );
}

fn report_code(directory: &Path) -> i64 {
    let report: Value =
        serde_json::from_slice(&fs::read(directory.join("result.json")).unwrap()).unwrap();
    report["return_code"].as_i64().unwrap()
}

fn footer<'a>(gcode: &'a [u8], key: &str) -> Option<&'a str> {
    let prefix = format!("; {key} = ");
    gcode
        .split(|byte| *byte == b'\n')
        .find_map(|line| line.strip_prefix(prefix.as_bytes()))
        .map(|value| str::from_utf8(value).unwrap())
}
