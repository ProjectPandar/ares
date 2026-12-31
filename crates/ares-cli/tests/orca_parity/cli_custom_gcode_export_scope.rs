#![cfg(target_os = "linux")]

use crate::runner::native_command::Command;
use std::process::Output;
use std::{
    fs,
    io::{Cursor, Read, Write},
};

use ares_core::{ConfigOverrides, GenerationMetadata, SlicerContext};
use serde_json::{Value, json};

use crate::OrcaRunner;

const CUBE: &[u8] = include_bytes!("../../../../tests/parity/mesh-edge-pairing/cube-control.3mf");
const MOST_USED: &[u8] = include_bytes!(
    "../../../../tests/parity/bbl-type1-tower/support-caps-machine-end-most-used-extruder.3mf"
);
const CURR_PHYSICAL: &[u8] = include_bytes!(
    "../../../../tests/parity/bbl-type1-tower/support-caps-machine-end-curr-physical-extruder.3mf"
);
const SAFE_POS: &[u8] = include_bytes!(
    "../../../../tests/parity/bbl-type1-tower/support-caps-machine-end-timelapse-safe-pos.3mf"
);
const TIMELAPSE_TYPE: &[u8] = include_bytes!(
    "../../../../tests/parity/bbl-type1-tower/support-caps-machine-end-timelapse-type.3mf"
);
const FILAMENT_EXTRUDER: &[u8] = include_bytes!(
    "../../../../tests/parity/bbl-type1-tower/support-caps-machine-end-filament-extruder.3mf"
);
const CHANGE_EXTRUDER: &[u8] = include_bytes!(
    "../../../../tests/parity/bbl-type1-tower/support-caps-change-filament-extruder.3mf"
);
const CHANGE_EXTRUDER_TOWER_OFF: &[u8] = include_bytes!(
    "../../../../tests/parity/bbl-type1-tower/support-caps-change-filament-extruder-tower-off.3mf"
);
const CHANGE_NEXT: &[u8] = include_bytes!(
    "../../../../tests/parity/bbl-type1-tower/support-caps-change-filament-next-extruder.3mf"
);
const CHANGE_NEXT_TOWER_OFF: &[u8] = include_bytes!(
    "../../../../tests/parity/bbl-type1-tower/support-caps-change-filament-next-extruder-tower-off.3mf"
);
const FILAMENT_START_EXTRUDER: &[u8] = include_bytes!(
    "../../../../tests/parity/bbl-type1-tower/support-caps-filament-start-extruder.3mf"
);
const FILAMENT_END_EXTRUDER: &[u8] = include_bytes!(
    "../../../../tests/parity/bbl-type1-tower/support-caps-filament-end-extruder.3mf"
);
const START: &str =
    "{global scope_probe = 2; scope_probe = scope_probe + 1}\n; scope_start={scope_probe}";
const LAYER_READ: &str = "; scope_before={scope_probe}";
const LAYER_STEP: &str = "{if scope_probe < 7}\n; scope_before={scope_probe}\n{global scope_probe = scope_probe; scope_probe = scope_probe + 2}\n; scope_after={scope_probe}\n{endif}";
const END: &str = "; scope_end={scope_probe}";

fn project(templates: (&str, &str, &str)) -> Vec<u8> {
    let (start, layer, end) = templates;
    let mut input = zip::ZipArchive::new(Cursor::new(CUBE)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut file = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            settings["machine_start_gcode"] = json!(start);
            settings["before_layer_change_gcode"] = json!("G92 E0");
            settings["layer_change_gcode"] = json!(layer);
            settings["machine_end_gcode"] = json!(end);
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        output
            .start_file(file.name(), zip::write::SimpleFileOptions::DEFAULT)
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn slice_pair(
    label: &str,
    templates: (&str, &str, &str),
    expected_exit: i32,
) -> Option<[(Output, Option<String>); 2]> {
    slice_pair_input(label, &project(templates), expected_exit, "1")
}

fn slice_pair_input(
    label: &str,
    input_bytes: &[u8],
    expected_exit: i32,
    slice_plate: &str,
) -> Option<[(Output, Option<String>); 2]> {
    let runner = OrcaRunner::from_env().unwrap()?;
    let directory = tempfile::Builder::new()
        .prefix(label)
        .tempdir_in(runner.work_dir())
        .unwrap()
        .keep();
    let input = directory.join("input.3mf");
    let out = directory.join("out");
    fs::write(&input, input_bytes).unwrap();
    fs::create_dir(&out).unwrap();
    let args = ["--slice", slice_plate, "--outputdir", "out", "input.3mf"];
    let results = [
        ("native", Command::new(runner.bin())),
        ("ares", Command::new(env!("CARGO_BIN_EXE_ares"))),
    ]
    .map(|(side, mut command)| {
        let result = command.current_dir(&directory).args(args).output().unwrap();
        fs::write(directory.join(format!("{side}.stdout")), &result.stdout).unwrap();
        fs::write(directory.join(format!("{side}.stderr")), &result.stderr).unwrap();
        fs::write(
            directory.join(format!("{side}.exit")),
            format!("{:?}\n", result.status.code()),
        )
        .unwrap();
        let gcode = out.join("plate_1.gcode");
        let gcode = if gcode.exists() {
            let saved = directory.join(format!("{side}.gcode"));
            fs::rename(gcode, &saved).unwrap();
            Some(fs::read_to_string(saved).unwrap())
        } else {
            None
        };
        let result_json = out.join("result.json");
        if result_json.exists() {
            fs::rename(result_json, directory.join(format!("{side}.result.json"))).unwrap();
        }
        (result, gcode)
    });
    for (result, _) in &results {
        assert_eq!(result.status.code(), Some(expected_exit), "{directory:?}");
    }
    Some(results)
}

fn markers(gcode: &str) -> Vec<&str> {
    gcode
        .lines()
        .filter(|line| line.starts_with("; scope_"))
        .collect()
}

#[test]
fn custom_gcode_globals_are_shared_from_start_through_layers_and_end() {
    let Some([(_, native), (_, ares)]) = slice_pair("export-globals", (START, LAYER_STEP, END), 0)
    else {
        return;
    };
    let native = native.unwrap();
    let ares = ares.unwrap();
    assert_eq!(
        markers(&native),
        [
            "; scope_start=3",
            "; scope_before=3",
            "; scope_after=5",
            "; scope_before=5",
            "; scope_after=7",
            "; scope_end=7",
        ]
    );
    assert_eq!(markers(&ares), markers(&native));
}

fn assert_layer_failure(label: &str, (start, layer): (&str, &str), message: &str) {
    let Some(results) = slice_pair(label, (start, layer, ""), 156) else {
        return;
    };
    for (result, gcode) in results {
        assert!(gcode.is_none());
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(text.contains(&format!(
            "layer_change_gcode Parsing error at line 1: {message}"
        )));
    }
}

#[test]
fn custom_gcode_locals_are_not_visible_in_later_templates() {
    assert_layer_failure(
        "export-locals",
        (&START.replacen("global", "local", 1), LAYER_READ),
        "Not a variable name",
    );
}

#[test]
fn custom_gcode_global_cannot_be_redeclared_as_local_in_a_later_template() {
    assert_layer_failure(
        "export-scope-collision",
        (START, "{local scope_probe = 1}"),
        "Variable name already defined in global scope",
    );
}

#[tokio::test]
async fn custom_gcode_globals_are_not_visible_in_an_independent_export() {
    async fn slice(input: &[u8]) -> Result<Vec<u8>, ares_core::SliceError> {
        ares_core::slice_project_plate_validated(
            input,
            GenerationMetadata::default(),
            Some(1),
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        )
        .await
    }

    let first = slice(&project((START, LAYER_STEP, END))).await.unwrap();
    let first = String::from_utf8(first).unwrap();
    assert!(markers(&first).contains(&"; scope_end=7"));

    let error = slice(&project(("", LAYER_READ, ""))).await.unwrap_err();
    assert!(
        error
            .to_string()
            .contains("layer_change_gcode Parsing error at line 1: Not a variable name")
    );
}

fn probe_lines(gcode: &str) -> Vec<&str> {
    gcode
        .lines()
        .filter(|line| line.starts_with(";PROBE "))
        .collect()
}

fn assert_machine_end_rejection(label: &str, fixture: &[u8]) {
    let Some(results) = slice_pair_input(label, fixture, 156, "0") else {
        return;
    };
    let mut error_lines = Vec::new();
    for (result, gcode) in &results {
        assert!(gcode.is_none());
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        let line = text
            .lines()
            .find(|line| line.contains("Parsing error"))
            .unwrap();
        assert_eq!(
            line,
            "machine_end_gcode Parsing error at line 1: Not a variable name"
        );
        error_lines.push(line.to_owned());
    }
    assert_eq!(error_lines[0], error_lines[1]);
}

#[test]
fn custom_gcode_machine_end_rejects_most_used_physical_extruder_like_native() {
    assert_machine_end_rejection("machine-end-most-used", MOST_USED);
}

#[test]
fn custom_gcode_machine_end_rejects_curr_physical_extruder_like_native() {
    assert_machine_end_rejection("machine-end-curr", CURR_PHYSICAL);
}

#[test]
fn custom_gcode_machine_end_rejects_has_timelapse_safe_pos_like_native() {
    assert_machine_end_rejection("machine-end-safe-pos", SAFE_POS);
}

#[test]
fn custom_gcode_machine_end_renders_configured_timelapse_type() {
    let Some([(_, native), (_, ares)]) =
        slice_pair_input("machine-end-timelapse-type", TIMELAPSE_TYPE, 0, "0")
    else {
        return;
    };
    let native = native.unwrap();
    let ares = ares.unwrap();
    assert_eq!(probe_lines(&native), [";PROBE timelapse_type=1"]);
    assert_eq!(probe_lines(&ares), probe_lines(&native));
}

#[test]
fn custom_gcode_machine_end_renders_filament_extruder_id() {
    let Some([(_, native), (_, ares)]) =
        slice_pair_input("machine-end-filament-extruder", FILAMENT_EXTRUDER, 0, "0")
    else {
        return;
    };
    let native = native.unwrap();
    let ares = ares.unwrap();
    assert_eq!(probe_lines(&native), [";PROBE filament_extruder_id=1"]);
    assert_eq!(probe_lines(&ares), probe_lines(&native));
}

fn assert_change_rejection(label: &str, fixture: &[u8]) {
    let Some(results) = slice_pair_input(label, fixture, 156, "0") else {
        return;
    };
    let mut error_lines = Vec::new();
    for (result, gcode) in &results {
        assert!(gcode.is_none());
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        let line = text
            .lines()
            .find(|line| line.contains("Parsing error"))
            .unwrap();
        assert_eq!(
            line,
            "change_filament_gcode Parsing error at line 2: Not a variable name"
        );
        error_lines.push(line.to_owned());
    }
    assert_eq!(error_lines[0], error_lines[1]);
}

fn assert_probe_render(label: &str, fixture: &[u8], key: &str, values: &[i64]) {
    let Some([(_, native), (_, ares)]) = slice_pair_input(label, fixture, 0, "0") else {
        return;
    };
    let native = native.unwrap();
    let ares = ares.unwrap();
    let expected: Vec<String> = values
        .iter()
        .map(|value| format!(";PROBE {key}={value}"))
        .collect();
    let expected: Vec<&str> = expected.iter().map(String::as_str).collect();
    assert_eq!(probe_lines(&native), expected);
    assert_eq!(probe_lines(&ares), probe_lines(&native));
}

#[test]
fn custom_gcode_change_filament_rejects_filament_extruder_id_type1() {
    assert_change_rejection("change-filament-extruder", CHANGE_EXTRUDER);
}

#[test]
fn custom_gcode_change_filament_rejects_filament_extruder_id_tower_off() {
    assert_change_rejection(
        "change-filament-extruder-tower-off",
        CHANGE_EXTRUDER_TOWER_OFF,
    );
}

#[test]
fn custom_gcode_change_filament_renders_next_extruder_type1() {
    assert_probe_render(
        "change-filament-next",
        CHANGE_NEXT,
        "next_extruder",
        &[0, 1, 0, 1],
    );
}

#[test]
fn custom_gcode_change_filament_renders_next_extruder_tower_off() {
    assert_probe_render(
        "change-filament-next-tower-off",
        CHANGE_NEXT_TOWER_OFF,
        "next_extruder",
        &[0, 1, 0, 1],
    );
}

#[test]
fn custom_gcode_change_filament_start_renders_filament_extruder_id() {
    assert_probe_render(
        "change-filament-start",
        FILAMENT_START_EXTRUDER,
        "filament_extruder_id",
        &[1, 0, 1, 0, 1],
    );
}

#[test]
fn custom_gcode_change_filament_end_renders_filament_extruder_id() {
    assert_probe_render(
        "change-filament-end",
        FILAMENT_END_EXTRUDER,
        "filament_extruder_id",
        &[0, 0, 1, 0, 1],
    );
}
