//! Collision-volume travel avoidance is a deferred P3 port. An active volume
//! that upstream would reroute a travel around must return the typed refusal
//! instead of silently emitting the straight travel.
use std::io::{Cursor, Read, Write};

use ares_core::{
    ConfigOverrides, GenerationMetadata, SliceError, SlicerContext, slice_project_plate_validated,
};
use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const FEATURE: &str = "bed_exclude_volumes travel avoidance";
const RING: &[u8] = include_bytes!("../../../tests/parity/outer-inner-brim/rectangle.3mf");
const RING_VOLUME: &str = "109x104.5,111x104.5,111x108.5,109x108.5";
const J1_INNER: &[u8] = include_bytes!(
    "../../../tests/parity/brim-collision-volumes/j1-per-extruder-inner-only-empty.3mf"
);

fn slice(project: Vec<u8>) -> Result<Vec<u8>, SliceError> {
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

fn assert_refused(result: Result<Vec<u8>, SliceError>) {
    match result.unwrap_err() {
        SliceError::UnsupportedProjectFeature(feature) => assert_eq!(feature, FEATURE),
        other => panic!("unexpected slice error: {other:?}"),
    }
}

#[test]
fn active_crossing_collision_volume_is_refused_until_travel_avoidance_ported() {
    let project = edit_settings(RING, |settings| {
        settings["bed_exclude_volume_mode"] = json!("shared");
        settings["bed_exclude_volumes"] = json!(format!("0..0.25;{RING_VOLUME}"));
    });
    assert_refused(slice(project));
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
fn per_extruder_active_crossing_collision_volume_is_refused() {
    let project = edit_settings(J1_INNER, |settings| {
        settings["bed_exclude_volume_mode"] = json!("per_extruder");
        settings["extruder_bed_exclude_volumes"] = json!([
            "0..0.25;143x51,145.5x51,145.5x59,143x59|0..0.25;143x111,145.5x111,145.5x119,143x119",
            ""
        ]);
    });
    assert_refused(slice(project));
}
