use ares_core::GenerationMetadata;
use serde_json::{Value, json};

use crate::{
    OrcaRunner,
    runner::{native_api_cli::NativeCase, profile_entry::plater_archive::rewrite_archive},
};

const PROJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/type1-nozzle-change-markers/cross-head.3mf");
const CHANGE: &str = "; NOZZLE_CHANGE_START OF0 NF1 ON1 NN0";

fn slice(runner: &OrcaRunner, label: &str, edit: impl Fn(&mut Value)) -> String {
    let project = rewrite_archive(PROJECT, |name, text| {
        if name != "Metadata/project_settings.config" {
            return None;
        }
        let mut settings: Value = serde_json::from_str(text).unwrap();
        let script = settings["change_filament_gcode"].as_str().unwrap();
        // The active cross-head script omits X. Native GCode.cpp:1521–1538
        // reads an uninitialized gcode_last_pos axis unless the script sets it.
        settings["change_filament_gcode"] = json!(format!(
            "{}\nG1 X80 Y265 F18000\n",
            script.trim_end_matches('\n')
        ));
        edit(&mut settings);
        Some(settings.to_string())
    });
    let case = NativeCase::slice(runner, &project, label);
    assert!(case.native.lines().any(|line| line == CHANGE));
    case.compare(GenerationMetadata::default());
    case.native
}

fn set_vector(settings: &mut Value, key: &str, value: &str) {
    let len = settings[key].as_array().unwrap().len();
    settings[key] = json!(vec![value; len]);
}

fn assert_exports_timing(gcode: &str) {
    assert!(
        gcode
            .lines()
            .any(|line| line.starts_with("; model printing time: "))
    );
    assert!(
        gcode
            .lines()
            .filter(|line| line.starts_with("M73 P"))
            .count()
            > 2
    );
}

fn t1_thermal_command<'a>(gcode: &'a str, action: &str) -> &'a str {
    let mut commands = gcode
        .lines()
        .filter(|line| line.starts_with("M104 T1 ") && line.ends_with(action));
    let command = commands.next().unwrap();
    assert!(commands.next().is_none());
    command
}

#[test]
fn h2d_cross_head_swap_exports_model_time_and_progress() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    assert_exports_timing(&slice(&runner, "h2d-cross-head-full-", |_| {}));
}

#[test]
fn h2d_cross_head_swap_exports_progress_with_simple_machine_scripts() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let native = slice(&runner, "h2d-cross-head-simple-", |settings| {
        settings["machine_start_gcode"] = json!("G90\nM83\n");
        settings["layer_change_gcode"] = json!("");
        settings["machine_end_gcode"] = json!("M400\n");
    });
    assert_exports_timing(&native);
}

#[test]
fn h2d_preheat_delta_lowers_the_incoming_hotend_target() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let control = slice(&runner, "h2d-preheat-delta-control-", |_| {});
    let variant = slice(&runner, "h2d-preheat-delta-", |settings| {
        set_vector(settings, "filament_preheat_temperature_delta", "12");
    });
    for (gcode, target) in [(&control, 220), (&variant, 208)] {
        assert_eq!(
            t1_thermal_command(gcode, ";Multi extruder pre heating"),
            format!("M104 T1 S{target} N0 ;Multi extruder pre heating"),
        );
    }
}

#[test]
fn h2d_slower_hotend_cooling_raises_the_idle_head_target() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let control = slice(&runner, "h2d-cooling-rate-control-", |_| {});
    let variant = slice(&runner, "h2d-cooling-rate-", |settings| {
        set_vector(settings, "hotend_cooling_rate", "0.25");
    });
    // 2.5.5 GCode.cpp:11011 computes the pre-cooling target as 49 for rate 0.25.
    for (gcode, target) in [(&control, 25), (&variant, 49)] {
        assert_eq!(
            t1_thermal_command(gcode, ";Multi extruder pre cooling"),
            format!("M104 T1 S{target} N0 ;Multi extruder pre cooling"),
        );
    }
}

#[test]
fn h2d_faster_hotend_heating_places_preheat_closer_to_the_swap() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let before_swap = |gcode: &str| {
        let command = t1_thermal_command(gcode, ";Multi extruder pre heating");
        assert_eq!(command, "M104 T1 S220 N0 ;Multi extruder pre heating");
        let (_, after_preheat) = gcode.split_once(command).unwrap();
        let (span, _) = after_preheat.split_once(CHANGE).unwrap();
        span.lines().count()
    };
    let control = slice(&runner, "h2d-heating-rate-control-", |settings| {
        set_vector(settings, "hotend_heating_rate", "2");
    });
    let variant = slice(&runner, "h2d-heating-rate-", |settings| {
        set_vector(settings, "hotend_heating_rate", "8");
    });
    assert!(before_swap(&variant) < before_swap(&control));
}
