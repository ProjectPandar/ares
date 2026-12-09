use crate::{OrcaRunner, golden, runner::native_api_cli::NativeCase};
use ares_core::GenerationMetadata;
use serde_json::{Value, json};
use std::io::Cursor;
use zip::write::SimpleFileOptions;

const CUBE: &[u8] = include_bytes!("../../../../tests/parity/wipe-inward/enabled-inner-outer.3mf");
const J1: &[u8] =
    include_bytes!("../../../../tests/parity/j1-used-extruder-follows-emitted-tools/both-used.3mf");
const H2C: &[u8] = include_bytes!(
    "../../../../tests/parity/filament-group-flush-mechanisms/h2c_manual_multi_nozzle_two_filaments.3mf"
);
const SETTINGS: &str = "Metadata/project_settings.config";

fn project(base: &[u8], edits: &[(&str, Value)]) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let entry = input.by_index(index).unwrap();
        if entry.name() != SETTINGS {
            output.raw_copy_file(entry).unwrap();
            continue;
        }
        let mut settings: Value = serde_json::from_reader(entry).unwrap();
        for (key, value) in edits {
            settings[*key] = value.clone();
        }
        output
            .start_file(SETTINGS, SimpleFileOptions::DEFAULT)
            .unwrap();
        serde_json::to_writer(&mut output, &settings).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn slice(runner: &OrcaRunner, name: &str, bytes: &[u8]) -> NativeCase {
    NativeCase::slice(runner, bytes, &format!("retraction-option-{name}-"))
}

fn compare(case: &NativeCase) {
    case.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

fn executable(native: &str) -> &str {
    let (_, tail) = native.split_once("; EXECUTABLE_BLOCK_START\n").unwrap();
    tail.split_once("; EXECUTABLE_BLOCK_END").unwrap().0
}

fn first_wipe(native: &str) -> Vec<&str> {
    let (_, tail) = executable(native).split_once(";WIPE_START\n").unwrap();
    let (block, _) = tail.split_once(";WIPE_END\n").unwrap();
    let moves: Vec<_> = block
        .lines()
        .filter(|line| line.starts_with("G1 X") && line.contains(" Y"))
        .collect();
    assert!(!moves.is_empty(), "Native must execute an XY wipe");
    moves
}

fn axis(line: &str, axis: char) -> f64 {
    line.split_once(';')
        .map_or(line, |(code, _)| code)
        .split_whitespace()
        .find_map(|word| word.strip_prefix(axis))
        .unwrap()
        .parse()
        .unwrap()
}

#[test]
fn stock_wipe_reservation_and_offset_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare(&slice(&runner, "wipe-stock-values", CUBE));
}

// GCode.cpp:538-565,10838-10862; Extruder.cpp:210-212.
fn reserves_extrusion_after_wipe(key: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let control = slice(&runner, "wipe-stock-values", CUBE);
    let changed = slice(&runner, key, &project(CUBE, &[(key, json!(["25%"]))]));
    let wiped =
        |native: &str| -> f64 { first_wipe(native).iter().map(|line| -axis(line, 'E')).sum() };
    let reserved = wiped(&changed.native);
    assert!(reserved > 0.0 && reserved < wiped(&control.native));
    compare(&changed);
}

#[test]
fn machine_after_wipe_reserves_part_of_the_retract() {
    reserves_extrusion_after_wipe("retract_after_wipe");
}

#[test]
fn filament_after_wipe_overrides_machine_reservation() {
    reserves_extrusion_after_wipe("filament_retract_after_wipe");
}

#[test]
fn inward_distance_moves_the_outer_wall_wipe_path() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let control = slice(&runner, "wipe-stock-values", CUBE);
    let changed = slice(
        &runner,
        "wipe_inward_distance",
        &project(CUBE, &[("wipe_inward_distance", json!("25%"))]),
    );
    // GCode.cpp:8779-8815 resolves the fraction of the actual wall width.
    let path = |native: &str| -> Vec<_> {
        first_wipe(native)
            .iter()
            .map(|line| (axis(line, 'X'), axis(line, 'Y')))
            .collect()
    };
    assert_ne!(path(&control.native), path(&changed.native));
    compare(&changed);
}

fn j1_project(variant: Option<(&str, Value)>) -> Vec<u8> {
    // Read the old tool's actual writer state after the retract, before the change.
    // GCode.cpp:11061-11088,2243-2260; GCodeWriter.cpp:1468-1475.
    let filament_end = "; tool restart extra {e_restart_extra[current_extruder]}";
    let mut edits = vec![
        ("gcode_comments", json!("1")),
        ("filament_end_gcode", json!([filament_end, filament_end])),
    ];
    edits.extend(variant);
    project(J1, &edits)
}

fn assert_both_tools(body: &str) {
    for tool in ["T0", "T1"] {
        assert!(
            body.lines()
                .any(|line| line.split_whitespace().next() == Some(tool)),
            "Native did not select {tool}"
        );
    }
}

fn j1_body(native: &str) -> &str {
    let (_, printing) = executable(native).split_once(";LAYER_CHANGE\n").unwrap();
    assert_both_tools(printing);
    printing
}

#[test]
fn stock_toolchange_retraction_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare(&slice(
        &runner,
        "toolchange-stock-values",
        &j1_project(None),
    ));
}

#[test]
fn filament_toolchange_retract_length_changes_recovery_move() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let key = "filament_retract_length_toolchange";
    let control = slice(&runner, "toolchange-stock-values", &j1_project(None));
    let changed = slice(
        &runner,
        key,
        &j1_project(Some((key, json!(["3.5", "3.5"])))),
    );
    let recovery = |native: &str| {
        j1_body(native)
            .lines()
            .filter(|line| line.starts_with("G1 E") && line.ends_with("; unretract"))
            .map(|line| axis(line, 'E'))
            .reduce(f64::max)
            .unwrap()
    };
    assert_eq!(recovery(&control.native), 2.0);
    assert_eq!(recovery(&changed.native), 3.5);
    compare(&changed);
}

#[test]
fn filament_toolchange_restart_extra_reaches_outgoing_tool_script() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let key = "filament_retract_restart_extra_toolchange";
    let control = slice(&runner, "toolchange-stock-values", &j1_project(None));
    let changed = slice(
        &runner,
        key,
        &j1_project(Some((key, json!(["0.25", "0.25"])))),
    );
    let extra = |native: &str| -> f64 {
        j1_body(native)
            .lines()
            .find_map(|line| line.strip_prefix("; tool restart extra "))
            .unwrap()
            .parse()
            .unwrap()
    };
    assert_eq!(extra(&control.native), 0.0);
    assert_eq!(extra(&changed.native), 0.25);
    compare(&changed);
}

fn firmware_project(value: &str) -> Vec<u8> {
    project(
        H2C,
        &[("deretract_speed_extruder_change", json!(vec![value; 5]))],
    )
}

#[test]
fn stock_firmware_deretract_speed_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare(&slice(
        &runner,
        "firmware-stock-value",
        &firmware_project("15"),
    ));
}

#[test]
fn firmware_deretract_speed_is_not_emitted_by_the_slicer() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let stock = slice(&runner, "firmware-stock-value", &firmware_project("15"));
    let changed = slice(
        &runner,
        "deretract_speed_extruder_change",
        &firmware_project("17"),
    );
    assert_both_tools(executable(&changed.native));
    // PrintConfig.cpp:6478-6489; GCode.cpp:8319-8322. Compare the entire
    // Native stream because this device setting should not reach the dump either.
    let normalize = |case: &NativeCase| {
        golden::normalize_one_generator_line(case.native.as_bytes(), golden::GeneratorKind::Orca)
            .unwrap()
    };
    assert!(golden::first_difference(&normalize(&stock), &normalize(&changed)).is_none());
    compare(&changed);
}
