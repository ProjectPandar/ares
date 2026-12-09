use super::{OrcaRunner, OsString, Path, Value, fixture_inputs, fs, json, slice};

const AUTO: &str = "Auto For Flush";
const MANUAL: &str = "Manual";
const MAP: &str = "--filament-map";
const MODE: &str = "--filament-map-mode";
const AUTO_IDENTITY: ExpectedMap = (AUTO, "1,2", "0,1", "F4200");
const MANUAL_IDENTITY: ExpectedMap = (MANUAL, "1,2", "0,1", "F4200");
const MANUAL_REVERSED: ExpectedMap = (MANUAL, "2,1", "1,0", "F1800");
type ExpectedMap = (&'static str, &'static str, &'static str, &'static str);

#[test]
fn fresh_plate_uses_auto_mapping_over_a_manual_process_preset() {
    compare(Some(MANUAL), &[], AUTO_IDENTITY);
}

#[test]
fn fresh_plate_keeps_an_auto_process_preset() {
    compare(Some(AUTO), &[], AUTO_IDENTITY);
}

#[test]
fn fresh_plate_defaults_to_auto_mapping_on_one_head() {
    compare(None, &[], (AUTO, "1", "0", ""));
}

#[test]
fn one_head_resets_the_explicit_map_before_print_apply() {
    compare(None, &[MAP, "2"], (AUTO, "1", "0", ""));
}

#[test]
fn auto_map_identity_is_a_passing_control() {
    compare(Some(MANUAL), &[MAP, "1,2"], AUTO_IDENTITY);
}

#[test]
fn auto_map_keeps_the_explicit_unused_slot() {
    compare(Some(MANUAL), &[MAP, "2,1"], (AUTO, "2,2", "1,1", "F4200"));
}

#[test]
fn explicit_manual_mode_overrides_the_fresh_plate_without_a_map() {
    compare(
        Some(MANUAL),
        &[MODE, MANUAL],
        (MANUAL, "1,1", "0,0", "F1800"),
    );
}

#[test]
fn manual_identity_selects_the_second_head() {
    compare(Some(MANUAL), &[MODE, MANUAL, MAP, "1,2"], MANUAL_IDENTITY);
}

#[test]
fn manual_reversed_selects_the_first_head() {
    compare(Some(MANUAL), &[MODE, MANUAL, MAP, "2,1"], MANUAL_REVERSED);
}

#[test]
fn short_manual_map_grows_with_ones_after_the_overlay() {
    compare(Some(MANUAL), &[MODE, MANUAL, MAP, "2"], MANUAL_REVERSED);
}

#[test]
fn repeated_manual_map_operands_append_in_argv_order() {
    compare(
        Some(MANUAL),
        &[MODE, MANUAL, MAP, "2", MAP, "1"],
        MANUAL_REVERSED,
    );
}

#[test]
fn repeated_manual_map_keeps_the_second_operand() {
    compare(
        Some(MANUAL),
        &[MODE, MANUAL, MAP, "1", MAP, "2"],
        MANUAL_IDENTITY,
    );
}

#[test]
fn explicit_auto_match_and_map_override_the_fresh_plate() {
    compare(
        Some(MANUAL),
        &[MODE, "Auto For Match", MAP, "2,1"],
        ("Auto For Match", "2,2", "1,1", "F4200"),
    );
}

#[test]
fn nil_initial_travel_speed_is_a_slice_failure() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let argv = arguments(root, Some(AUTO), "30,nil", &[]);
    crate::case_support::nonfinite_feedrate::assert_failure(root, &argv);
}

#[test]
fn selected_first_or_sole_travel_nil_is_a_slice_failure() {
    for speed in ["nil,70", "nil"] {
        let Some(runner) = OrcaRunner::from_env().unwrap() else {
            return;
        };
        let root = runner.work_dir();
        let argv = arguments(root, Some(MANUAL), speed, &[MODE, MANUAL]);
        crate::case_support::nonfinite_feedrate::assert_failure(root, &argv);
    }
}

#[test]
fn second_head_uses_70_with_an_unused_nil_in_the_first_column() {
    compare_speed(
        Some(MANUAL),
        &[MODE, MANUAL, MAP, "1,2"],
        MANUAL_IDENTITY,
        "nil,70",
    );
}

#[test]
fn first_head_uses_30_with_an_unused_nil_in_the_second_column() {
    compare_speed(
        Some(MANUAL),
        &[MODE, MANUAL],
        MANUAL_IDENTITY_FIRST,
        "30,nil",
    );
}

const MANUAL_IDENTITY_FIRST: ExpectedMap = (MANUAL, "1,1", "0,0", "F1800");

fn compare(preset_mode: Option<&str>, extras: &[&str], expected: ExpectedMap) {
    compare_speed(preset_mode, extras, expected, "30,70");
}

fn compare_speed(preset_mode: Option<&str>, extras: &[&str], expected: ExpectedMap, speed: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped(
            "fresh plate filament mapping requires Native OrcaSlicer",
        );
        return;
    };
    let root = runner.work_dir();
    let argv = arguments(root, preset_mode, speed, extras);
    let (_, native) = slice(runner.bin(), root, "native", &argv);
    assert_map(&native, expected, root);
    let (_, ares) = slice(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    assert_map(&ares, expected, root);
    assert!(
        ares == native,
        "complete ordered G-code differs at {root:?}"
    );
}

fn arguments(
    root: &Path,
    preset_mode: Option<&str>,
    speed: &str,
    extras: &[&str],
) -> Vec<OsString> {
    let (settings, filament, input) = fixture_inputs(root);
    let mut filaments = filament.clone();
    if let Some(preset_mode) = preset_mode {
        let variant = ["Direct Drive Standard"; 2];
        edit_preset(&root.join("machine.json"), |machine| {
            for (key, value) in [
                ("nozzle_diameter", json!(["0.4", "0.4"])),
                ("extruder_type", json!(["Direct Drive", "Direct Drive"])),
                ("nozzle_volume_type", json!(["Standard", "Standard"])),
                ("printer_extruder_id", json!(["1", "2"])),
                ("printer_extruder_variant", json!(variant)),
                ("extruder_variant_list", json!(variant)),
                ("single_extruder_multi_material", json!("0")),
                ("gcode_flavor", json!("reprapfirmware")),
                ("machine_start_gcode", json!("G90\nM83")),
                ("change_filament_gcode", json!("")),
                ("machine_end_gcode", json!("")),
                ("printer_agent", json!("")),
            ] {
                machine.insert(key.to_owned(), value);
            }
        });
        edit_preset(&root.join("process.json"), |process| {
            for (key, value) in [
                ("filament_map_mode", json!(preset_mode)),
                ("print_extruder_id", json!(["1", "2"])),
                ("print_extruder_variant", json!(variant)),
                ("enable_prime_tower", json!("0")),
                ("travel_speed", json!(["150", "150"])),
                ("default_acceleration", json!(["1000", "1000"])),
                ("travel_acceleration", json!(["500", "500"])),
                ("default_jerk", json!(["9", "9"])),
                ("initial_layer_acceleration", json!(["0", "0"])),
                ("outer_wall_filament_id", json!("2")),
                ("inner_wall_filament_id", json!("2")),
                ("bottom_surface_filament_id", json!("2")),
                ("top_surface_filament_id", json!("2")),
                ("internal_solid_filament_id", json!("2")),
                ("sparse_infill_filament_id", json!("2")),
            ] {
                process.insert(key.to_owned(), value);
            }
        });
        let second = root.join("second-filament.json");
        fs::copy(&filament, &second).unwrap();
        edit_preset(&second, |preset| {
            preset.insert("filament_start_gcode".into(), json!(["; second filament"]));
        });
        filaments.push(';');
        filaments.push_str(second.to_str().unwrap());
    }
    let mut argv = vec![
        "--debug",
        "0",
        "--arrange",
        "0",
        "--outputdir",
        "out",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filaments,
        "--load-filament-ids",
        "1",
        "--slice",
        "0",
    ];
    let travel_speed = format!("--initial-layer-travel-speed={speed}");
    if preset_mode.is_some() {
        argv.push(&travel_speed);
    }
    argv.extend_from_slice(extras);
    let argv = argv
        .into_iter()
        .map(OsString::from)
        .chain([input.into_os_string()])
        .collect::<Vec<_>>();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    argv
}

fn edit_preset(path: &Path, edit: impl FnOnce(&mut serde_json::Map<String, Value>)) {
    let mut preset = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    edit(&mut preset);
    fs::write(path, serde_json::to_vec_pretty(&preset).unwrap()).unwrap();
}

fn assert_map(gcode: &[u8], (mode, map, physical, feed): ExpectedMap, root: &Path) {
    let gcode = std::str::from_utf8(gcode).unwrap();
    for (key, expected) in [
        ("filament_map_mode", mode),
        ("filament_map", map),
        ("filament_map_2", physical),
    ] {
        let prefix = format!("; {key} = ");
        let actual = gcode.lines().find_map(|line| line.strip_prefix(&prefix));
        assert_eq!(actual, Some(expected), "{key} at {root:?}");
    }
    if !feed.is_empty() {
        let early_travel = gcode.lines().find(|line| {
            line.starts_with("G1 ") && (line.ends_with(" F1800") || line.ends_with(" F4200"))
        });
        assert_eq!(
            early_travel.and_then(|line| line.split_ascii_whitespace().last()),
            Some(feed),
            "head-specific first-layer travel feedrate at {root:?}"
        );
        if feed == "F4200" {
            assert!(gcode.lines().any(|line| line == "T1"), "T1 at {root:?}");
        }
    }
}
