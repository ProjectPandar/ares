use std::io::Cursor;

use ares_core::GenerationMetadata;
use serde_json::{Value, json};

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

const PROJECT: &[u8] = include_bytes!("../../../../tests/parity/bbl-type1-tower/enabled.3mf");
const DEFINED_XY: &str = "G1 X165 Y256 ; move Y to aside, prevent collision";

fn project(mode: &str, fast_multiplier: &str) -> Vec<u8> {
    rewrite_project(mode, fast_multiplier, None)
}

fn rewrite_project(mode: &str, fast_multiplier: &str, tower_y: Option<&str>) -> Vec<u8> {
    let mut source = zip::ZipArchive::new(Cursor::new(PROJECT)).unwrap();
    let mut dest = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut file = source.by_index(index).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_reader(&mut file).unwrap();
            let change = settings["change_filament_gcode"].as_str().unwrap();
            let y_only = "G1 Y256 ; move Y to aside, prevent collision";
            assert_eq!(change.matches(y_only).count(), 1);
            settings["change_filament_gcode"] = json!(change.replace(y_only, DEFINED_XY));
            settings["prime_volume_mode"] = json!(mode);
            settings["flush_multiplier"] = json!(["0.3"]);
            settings["flush_multiplier_fast"] = json!([fast_multiplier]);
            if let Some(y) = tower_y {
                settings["wipe_tower_y"] = json!([y]);
            }
            dest.start_file(file.name(), zip::write::SimpleFileOptions::default())
                .unwrap();
            serde_json::to_writer(&mut dest, &settings).unwrap();
        } else {
            dest.raw_copy_file(file).unwrap();
        }
    }
    dest.finish().unwrap().into_inner()
}

fn check(mode: &str, fast_multiplier: &str, first_pulse: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(
        &runner,
        &project(mode, fast_multiplier),
        &format!("type1-multiplier-{mode}-{fast_multiplier}-"),
    );
    assert!(case.native.lines().any(|line| line == DEFINED_XY));
    let first_flush = case
        .native
        .split_once("\n; FLUSH_START\n")
        .unwrap()
        .1
        .split_once("\n; FLUSH_END\n")
        .unwrap()
        .0;
    assert_eq!(
        first_flush
            .lines()
            .find(|line| line.starts_with("G1 E") && line.ends_with(" F50")),
        Some(first_pulse)
    );
    case.compare(GenerationMetadata::default());
}

#[test]
fn type1_fast_purge_multiplier_uses_configured_value() {
    check("Fast", "1.2", "G1 E0.922926 F50");
}

#[test]
fn type1_fast_purge_multiplier_matches_equal_value() {
    check("Fast", "0.3", "G1 E0.357503 F50");
}

#[test]
fn type1_fast_purge_multiplier_is_inert_in_default_mode() {
    check("Default", "1.2", "G1 E0.357503 F50");
}

#[test]
fn type1_tower_footprint_uses_saving_prime_volume_mode() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let case = NativeCase::slice(
        &runner,
        &rewrite_project("Saving", "1.2", Some("230")),
        "type1-saving-footprint-",
    );
    assert!(
        case.native
            .lines()
            .any(|line| line == "; wipe_tower_y = 230.000")
    );
    case.compare(GenerationMetadata::default());
}
