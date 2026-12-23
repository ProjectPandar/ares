//! Collision-volume travel avoidance is active: a travel which would cross
//! an active volume is rerouted instead of refusing the project.
use std::io::{Cursor, Read, Write};

use ares_core::{
    ConfigOverrides, GenerationMetadata, OrcaString, ProjectSettings, SlicerContext,
    gcode_processor, slice_project_plate_validated,
};
use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const RING: &[u8] = include_bytes!("../../../tests/parity/outer-inner-brim/rectangle.3mf");
const RING_VOLUME: &str = "109x104.5,111x104.5,111x108.5,109x108.5";
const J1_INNER: &[u8] = include_bytes!(
    "../../../tests/parity/brim-collision-volumes/j1-per-extruder-inner-only-empty.3mf"
);

fn slice(project: Vec<u8>) -> Result<Vec<u8>, ares_core::SliceError> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(slice_project_plate_validated(
            project,
            GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
            None,
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        ))
}

fn edit_settings(source: &[u8], edit: impl Fn(&mut Value)) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        if entry.name() != "Metadata/project_settings.config" {
            output.raw_copy_file(entry).unwrap();
            continue;
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
        edit(&mut settings);
        output
            .start_file(entry.name(), SimpleFileOptions::default())
            .unwrap();
        output
            .write_all(&serde_json::to_vec(&settings).unwrap())
            .unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn active_crossing_collision_volume_still_slices() {
    let project = edit_settings(RING, |settings| {
        settings["bed_exclude_volume_mode"] = json!("shared");
        settings["bed_exclude_volumes"] = json!(format!("0..0.25;{RING_VOLUME}"));
    });
    let output = slice(project).expect("active collision-volume travel is rerouted");
    let text = String::from_utf8(output).unwrap();
    assert!(text.contains(";TYPE:Brim\n"));
}

#[test]
fn elevated_collision_volume_keeps_slicing() {
    let project = edit_settings(RING, |settings| {
        settings["bed_exclude_volume_mode"] = json!("shared");
        settings["bed_exclude_volumes"] = json!(format!("100..101;{RING_VOLUME}"));
    });
    slice(project).unwrap();
}

#[test]
fn empty_collision_volume_keeps_slicing() {
    let project = edit_settings(RING, |settings| {
        settings["bed_exclude_volume_mode"] = json!("shared");
        settings["bed_exclude_volumes"] = json!("");
    });
    slice(project).unwrap();
}

#[test]
fn per_extruder_active_crossing_collision_volume_still_slices() {
    let project = edit_settings(J1_INNER, |settings| {
        settings["bed_exclude_volume_mode"] = json!("per_extruder");
        settings["extruder_bed_exclude_volumes"] = json!([
            "0..0.25;143x51,145.5x51,145.5x59,143x59|0..0.25;143x111,145.5x111,145.5x119,143x119",
            ""
        ]);
    });
    let output = slice(project).expect("per-extruder collision-volume travel is rerouted");
    let text = String::from_utf8(output).unwrap();
    assert!(text.contains(";TYPE:Brim\n"));
}

fn path_check_settings(volume: &str) -> ProjectSettings {
    let mut settings = ProjectSettings::default();
    settings.printer.remaining.bed_exclude_volumes = OrcaString(volume.to_owned());
    settings
}

#[test]
fn path_checker_reports_travel_extrusion_and_retraction_conflicts() {
    let settings = path_check_settings("0..10;-1x-1,11x-1,11x1,-1x1");
    let cases = [
        (
            "G1 X0 Y0 Z0 F1200\nG1 X10 Y0 F1200\n",
            gcode_processor::EMoveType::Travel,
        ),
        (
            "G1 X0 Y0 Z0 F1200\nG1 X10 Y0 E1 F1200\n",
            gcode_processor::EMoveType::Extrude,
        ),
        (
            "G1 X0 Y0 Z0 F1200\nG1 E-1 F1200\n",
            gcode_processor::EMoveType::Retract,
        ),
    ];
    for (input, move_type) in cases {
        let output = gcode_processor::process_gcode(input, &settings, false, false);
        let result = &output.result;
        assert!(result.exclusion_volume_path_checked);
        assert!(result.exclusion_volume_path_conflict);
        assert_eq!(result.exclusion_volume_conflict_move_type, move_type);
        assert_eq!(result.exclusion_volume_conflict_gcode_id, 2);
        assert_eq!(result.exclusion_volume_conflict_move_id, 1);
        assert_eq!(result.exclusion_volume_conflict_extruder_id, 0);
        assert_eq!(result.exclusion_volume_conflict_region_id, 0);
        assert!(!result.exclusion_volume_conflict_used_unknown_z);
        assert_eq!(
            result.exclusion_volume_travel_conflict,
            move_type == gcode_processor::EMoveType::Travel
        );
        assert_eq!(
            result.exclusion_volume_extrusion_conflict,
            move_type == gcode_processor::EMoveType::Extrude
        );
        assert_eq!(
            result.exclusion_volume_other_motion_conflict,
            move_type == gcode_processor::EMoveType::Retract
        );
    }
}

#[test]
fn path_checker_reports_unknown_z_after_homing() {
    let settings = path_check_settings("5..10;-1x-1,11x-1,11x1,-1x1");
    let input = "G1 X0 Y0 Z0 F1200\nG28 Z\nG1 X10 Y0 E1 F1200\n";
    let output = gcode_processor::process_gcode(input, &settings, false, false);
    assert!(output.result.exclusion_volume_conflict_used_unknown_z);
    assert_eq!(output.result.exclusion_volume_conflict_gcode_id, 3);
}
