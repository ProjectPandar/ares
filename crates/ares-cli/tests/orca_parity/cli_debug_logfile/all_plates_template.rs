use std::io::{Cursor, Read, Write};

use serde_json::{Value, json};

use super::saved_template::{
    Expected, artifact_dir, compare_project, compare_single_plate_project,
};
use crate::runner::OrcaRunner;

#[test]
fn all_plates_template_failure_writes_the_default_log() {
    compare_single_plate_project("0", true, &[], Some("00000.log"));
}

#[test]
fn all_plates_template_failure_uses_the_requested_logfile() {
    compare_single_plate_project(
        "0",
        true,
        &["--debug", "1", "--logfile", "logs/slice.log"],
        Some("logs/slice.log"),
    );
}

#[test]
fn all_plates_template_failure_at_debug_zero_creates_no_log() {
    compare_single_plate_project("0", true, &["--debug", "0"], None);
}

#[test]
fn successful_all_plates_slice_at_default_verbosity_creates_no_log() {
    compare_single_plate_project("0", false, &[], None);
}

#[test]
fn later_template_failure_logs_plate_two_and_keeps_plate_one() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir("all-plates-template-log-");
    compare_project(
        &runner,
        &root,
        &two_plate_input(),
        ("0", &[]),
        Expected {
            invalid: true,
            report_plate: 2,
            publishes_plate_one: true,
            logfile: Some("00000.log"),
        },
    );
}

fn two_plate_input() -> Vec<u8> {
    let input = include_bytes!("../../../../../tests/parity/custom-gcode-overview/two-plates.3mf");
    let mut source = zip::ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for index in 0..source.len() {
        let mut member = source.by_index(index).unwrap();
        match member.name() {
            "3D/3dmodel.model" => {
                let mut xml = String::new();
                member.read_to_string(&mut xml).unwrap();
                // Keep the first cube below the template's height threshold.
                let transform = "1 0 0 0 1 0 0 0 1 110 110 5";
                assert_eq!(xml.matches(transform).count(), 1);
                let xml = xml.replace(transform, "1 0 0 0 1 0 0 0 0.5 110 110 2.5");
                output.start_file(member.name(), options).unwrap();
                output.write_all(xml.as_bytes()).unwrap();
            }
            "Metadata/project_settings.config" => {
                let mut settings: Value = serde_json::from_reader(&mut member).unwrap();
                settings["layer_change_gcode"] =
                    "; probe={if layer_z > 7}{unknown_export_probe}{endif}".into();
                for key in ["filament_settings_id", "default_filament_profile"] {
                    assert_eq!(settings[key], json!(["Creality Generic PLA"]));
                    settings[key] = json!(["CR-PLA @Ender-3-all"]);
                }
                output.start_file(member.name(), options).unwrap();
                serde_json::to_writer(&mut output, &settings).unwrap();
            }
            _ => output.raw_copy_file(member).unwrap(),
        }
    }
    output.finish().unwrap().into_inner()
}
