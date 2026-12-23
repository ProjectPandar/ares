use crate::{OrcaRunner, runner::native_api_cli::NativeCase};
use ares_core::GenerationMetadata;
use serde_json::{Value, json};
use std::io::Cursor;
use zip::write::SimpleFileOptions;

const J1: &[u8] = include_bytes!("../../../../tests/parity/type2-tower-entry-z/j1-two-tools.3mf");
const R1: &[u8] = include_bytes!("../../../../tests/parity/semm-ramming/R1.3mf");
const MYTOOL: &[u8] =
    include_bytes!("../../../../tests/parity/type2-tower-entry-z/mytoolchanger-two-tools.3mf");

#[test]
fn firmware_retraction_restores_modal_feedrate_on_reprapfirmware_fan_timing() {
    let project = rewrite(J1, |c| {
        c["gcode_flavor"] = json!("reprapfirmware");
        c["fan_kickstart"] = json!("0.5");
        c["fan_speedup_time"] = json!("0.7");
        c["fan_speedup_overhangs"] = json!("0");
        c["part_cooling_fan_min_pwm"] = json!("35");
    });
    compare(project, "firmware-retraction-rrf-fans-", |gcode| {
        assert!(gcode.contains("\nT1\n"));
        assert!(gcode.contains("; estimated printing time"));
    });
}

#[test]
fn firmware_retraction_restores_modal_feedrate_on_reprapfirmware_tcodes() {
    let project = rewrite(R1, |c| {
        c["gcode_flavor"] = json!("reprapfirmware");
        c["disable_m73"] = json!("0");
        c["enable_prime_tower"] = json!("0");
        c["layer_change_gcode"] =
            json!("{if layer_num==3}T-1\nT?\nTx\nTc\nT255\nT1000\nT1001\nT9\nM1020 S-1\n{endif}");
    });
    compare(project, "firmware-retraction-rrf-tcodes-", |gcode| {
        assert!(gcode.contains("\nT-1\n"));
        assert!(gcode.contains("; estimated printing time"));
    });
}

#[test]
fn firmware_retraction_restores_modal_feedrate_on_klipper_multitool() {
    compare(
        multitool_fw("klipper"),
        "firmware-retraction-klipper-",
        |gcode| {
            assert!(gcode.lines().any(|line| line.starts_with("G10 ")));
            assert!(gcode.lines().any(|line| line.starts_with("G11 ")));
        },
    );
}

#[test]
fn firmware_retraction_restores_modal_feedrate_on_marlin_multitool() {
    compare(
        multitool_fw("marlin"),
        "firmware-retraction-marlin-",
        |gcode| {
            assert!(gcode.lines().any(|line| line.starts_with("G10 ")));
            assert!(gcode.lines().any(|line| line.starts_with("G11 ")));
        },
    );
}

#[test]
fn firmware_retraction_uses_active_extruder_retraction_values() {
    for flavor in ["klipper", "marlin"] {
        let project = rewrite(MYTOOL, |c| {
            c["gcode_flavor"] = json!(flavor);
            c["machine_start_gcode"] = json!("G28\nG1 X5 Y5 F6000\n");
            c["use_firmware_retraction"] = json!("1");
            c["wipe"] = json!(["0", "0", "0", "0", "0"]);
            c["disable_m73"] = json!("0");
            c["ooze_prevention"] = json!("0");
            c["retraction_length"] = json!([
                "0.8", "0.8", "0.8", "6", "6", "6", "0.8", "0.8", "0.8", "0.8", "0.8", "0.8",
                "0.8", "0.8", "0.8"
            ]);
            c["retraction_speed"] = json!([
                "30", "30", "30", "5", "5", "5", "30", "30", "30", "30", "30", "30", "30", "30",
                "30"
            ]);
            c["deretraction_speed"] = json!([
                "30", "30", "30", "4", "4", "4", "30", "30", "30", "30", "30", "30", "30", "30",
                "30"
            ]);
            c["retract_restart_extra"] = json!([
                "0.5", "0.5", "0.5", "1.5", "1.5", "1.5", "0", "0", "0", "0", "0", "0", "0", "0",
                "0"
            ]);
        });
        compare(
            project,
            &format!("firmware-retraction-slots-{flavor}-"),
            |gcode| {
                assert!(gcode.contains("\nT1\n"));
                assert!(gcode.lines().any(|line| line.starts_with("G11 ")));
                assert!(gcode.contains("; estimated printing time"));
            },
        );
    }
}

fn multitool_fw(flavor: &str) -> Vec<u8> {
    rewrite(MYTOOL, |c| {
        c["gcode_flavor"] = json!(flavor);
        c["use_firmware_retraction"] = json!("1");
        c["wipe"] = json!(["0", "0", "0", "0", "0"]);
        c["exclude_object"] = json!("1");
        c["gcode_comments"] = json!("1");
        c["disable_m73"] = json!("0");
    })
}

fn compare(project: Vec<u8>, label: &str, inspect: impl FnOnce(&str)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(&runner, &project, label);
    inspect(&case.native);
    case.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

fn rewrite(source: &[u8], mut update: impl FnMut(&mut Value)) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let entry = archive.by_index(index).unwrap();
        if entry.name() != "Metadata/project_settings.config" {
            output.raw_copy_file(entry).unwrap();
            continue;
        }
        let mut config: Value = serde_json::from_reader(entry).unwrap();
        update(&mut config);
        output
            .start_file(
                "Metadata/project_settings.config",
                SimpleFileOptions::DEFAULT,
            )
            .unwrap();
        serde_json::to_writer(&mut output, &config).unwrap();
    }
    output.finish().unwrap().into_inner()
}
