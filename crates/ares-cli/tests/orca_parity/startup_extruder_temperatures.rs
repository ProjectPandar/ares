//! `GCode::_print_first_layer_extruder_temperatures` (`GCode.cpp:5581-5616`) and
//! `Print::extruders(false)` (`Print.cpp:730-805`) whole-G-code parity.

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};
use ares_core::GenerationMetadata;
use serde_json::{Value, json};
use std::io::Cursor;
use zip::write::SimpleFileOptions;

const TWO_TOOLS: &[u8] =
    include_bytes!("../../../../tests/parity/type2-tower-entry-z/mytoolchanger-two-tools.3mf");

#[test]
fn multihead_support_interface_filament_receives_startup_nozzle_temperature() {
    let project = build_project(&[
        ("enable_support", json!("1")),
        ("enforce_support_layers", json!("5")),
        ("support_filament", json!("2")),
        ("support_interface_filament", json!("3")),
        ("enable_prime_tower", json!("0")),
    ]);
    compare(project, "startup-temp-support-interface-", |gcode| {
        let (startup, _) = gcode.split_once("\n;TYPE:Custom\n").unwrap();
        assert!(
            startup.contains("M104 S220 T0 ; set nozzle temperature"),
            "T0 missing:\n{startup}"
        );
        assert!(
            startup.contains("M104 S220 T1 ; set nozzle temperature"),
            "T1 missing:\n{startup}"
        );
        assert!(
            startup.contains("M104 S220 T2 ; set nozzle temperature"),
            "T2 missing:\n{startup}"
        );
    });
}

#[test]
fn multihead_wipe_tower_filament_receives_startup_nozzle_temperature() {
    let project = build_project(&[
        ("enable_support", json!("0")),
        ("enable_prime_tower", json!("1")),
        ("wipe_tower_filament", json!("3")),
        ("wipe_tower_x", json!(["120"])),
        ("wipe_tower_y", json!(["180"])),
    ]);
    compare(project, "startup-temp-wipe-tower-filament-", |gcode| {
        let (startup, _) = gcode.split_once("\n;TYPE:Custom\n").unwrap();
        assert!(
            startup.contains("M104 S220 T0 ; set nozzle temperature"),
            "T0 missing:\n{startup}"
        );
        assert!(
            startup.contains("M104 S220 T1 ; set nozzle temperature"),
            "T1 missing:\n{startup}"
        );
        assert!(
            startup.contains("M104 S220 T2 ; set nozzle temperature"),
            "T2 missing:\n{startup}"
        );
    });
}

fn build_project(overrides: &[(&str, Value)]) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(TWO_TOOLS)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        if name == "Metadata/project_settings.config" {
            let mut config: Value = serde_json::from_reader(entry).unwrap();
            pad_two_entry_arrays(&mut config);
            config["gcode_flavor"] = json!("marlin2");
            config["machine_start_gcode"] = json!("; START\n");
            config["filament_colour"] = json!(["#F2754E", "#FFFFFF", "#0000FF"]);
            config["nozzle_temperature"] = json!(["220", "220", "220"]);
            config["nozzle_temperature_initial_layer"] = json!(["220", "220", "220"]);
            config["inherits_group"] = json!(["", "", "", "", ""]);
            config["flush_volumes_vector"] = json!(["140", "140", "140", "140", "140", "140"]);
            config["flush_volumes_matrix"] = json!(vec!["0"; 45]);
            for (key, value) in overrides {
                config[*key] = value.clone();
            }
            output
                .start_file(&name, SimpleFileOptions::DEFAULT)
                .unwrap();
            serde_json::to_writer(&mut output, &config).unwrap();
        } else {
            output.raw_copy_file(entry).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

fn pad_two_entry_arrays(config: &mut Value) {
    let Some(map) = config.as_object_mut() else {
        return;
    };
    for value in map.values_mut() {
        let Some(array) = value.as_array_mut() else {
            continue;
        };
        if array.len() == 2
            && let Some(first) = array.first().cloned()
        {
            array.push(first);
        }
    }
}

fn compare(project: Vec<u8>, label: &str, inspect: impl FnOnce(&str)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(&runner, &project, label);
    inspect(&case.native);
    case.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}
