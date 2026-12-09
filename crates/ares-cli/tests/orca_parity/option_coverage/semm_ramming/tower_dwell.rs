use crate::runner::{native_api_cli::sha, native_stream_case};
use serde_json::{Value, json};
use std::io::{Cursor, Read, Write};

const KLIPPER_BASE: &[u8] =
    include_bytes!("../../../../../../tests/parity/power-loss-recovery/empty-klipper.3mf");
const MARLIN_BASE: &[u8] = include_bytes!("../../../../../../tests/parity/semm-ramming/R1.3mf");
const SETTINGS: &str = "Metadata/project_settings.config";
const SOURCES: &[&str] = &[
    "WipeTower.cpp:724-729 wait_command",
    "WipeTower2.cpp:662-668 wait",
    "WipeTower2.cpp:1682-1688 cooling park",
];

fn project(flavor: &str, delayed: bool) -> Vec<u8> {
    let base = if flavor == "klipper" {
        KLIPPER_BASE
    } else {
        MARLIN_BASE
    };
    let mut source = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut file = source.by_index(index).unwrap();
        if file.name() != SETTINGS {
            output.raw_copy_file(file).unwrap();
            continue;
        }
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        let mut config: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(config["wipe_tower_type"], "type2");
        assert_eq!(config["enable_prime_tower"], "1");
        assert_eq!(config["single_extruder_multi_material"], "1");
        assert_eq!(config["enable_filament_ramming"], "1");
        assert_eq!(config["filament_toolchange_delay"], json!(["0", "0"]));
        assert_eq!(
            config["different_settings_to_system"]
                .as_array()
                .unwrap()
                .len(),
            4
        );
        config["gcode_flavor"] = json!(flavor);
        config["different_settings_to_system"][3] = json!("gcode_flavor");
        if delayed {
            config["filament_toolchange_delay"] = json!(["0.1255", "1.2345"]);
            config["different_settings_to_system"][1] = json!("filament_toolchange_delay");
            config["different_settings_to_system"][2] = json!("filament_toolchange_delay");
        }
        output
            .start_file(SETTINGS, zip::write::SimpleFileOptions::default())
            .unwrap();
        output
            .write_all(&serde_json::to_vec(&config).unwrap())
            .unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn check(label: &str, flavor: &str, delayed: bool) {
    let project = project(flavor, delayed);
    native_stream_case::check(
        ("type2-tower-dwell", SOURCES),
        label,
        &project,
        &sha(&project),
        (true, |reference, _| {
            let text = &reference.native;
            assert!(text.contains(&format!("; gcode_flavor = {flavor}\n")));
            assert_eq!(text.matches("; Cooling park\n").count(), 51);
            let klipper = flavor == "klipper";
            let first = if delayed && klipper { 26 } else { 0 };
            let second = if delayed && klipper { 25 } else { 0 };
            assert_eq!(text.matches("G4 P125\n").count(), first);
            assert_eq!(text.matches("G4 P1235\n").count(), second);
            let first = if delayed && !klipper { 26 } else { 0 };
            let second = if delayed && !klipper { 25 } else { 0 };
            assert_eq!(text.matches("G4 S0.125\n").count(), first);
            assert_eq!(text.matches("G4 S1.235\n").count(), second);
        }),
    );
}

#[test]
fn type2_tower_dwell_klipper_delayed_matches_native() {
    check("klipper-delayed", "klipper", true);
}

#[test]
fn type2_tower_dwell_klipper_zero_delay_matches_native() {
    check("klipper-zero", "klipper", false);
}

#[test]
fn type2_tower_dwell_marlin_delayed_matches_native() {
    check("marlin-delayed", "marlin", true);
}
