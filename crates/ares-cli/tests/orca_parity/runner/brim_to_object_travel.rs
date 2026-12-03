//! `GCode.cpp:6081–6087,10568–10591`: brim-to-object travel consumes the one-shot disable.

use std::io::{Cursor, Write};

use ares_core::GenerationMetadata;
use serde_json::{Map, Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::runner::{OrcaRunner, application, native_api_cli::NativeCase};

const J1: &[u8] =
    include_bytes!("../../../../../tests/parity/brim-collision-volumes/j1-per-extruder.3mf");
const ONE_CUBE: &[u8] =
    include_bytes!("../../../../../tests/parity/validation/kobra3-centered/0.4-outer-only.3mf");

fn project_with_settings(archive: &[u8], modify: impl FnOnce(&mut Map<String, Value>)) -> Vec<u8> {
    let mut settings = application::settings(archive).unwrap();
    modify(&mut settings);
    let mut source = ZipArchive::new(Cursor::new(archive)).unwrap();
    let mut dest = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let entry = source.by_index(index).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            dest.start_file(entry.name(), SimpleFileOptions::default())
                .unwrap();
            dest.write_all(&serde_json::to_vec(&settings).unwrap())
                .unwrap();
        } else {
            dest.raw_copy_file(entry).unwrap();
        }
    }
    dest.finish().unwrap().into_inner()
}

fn j1_empty(brim_type: &str) -> Vec<u8> {
    project_with_settings(J1, |settings| {
        settings.insert("brim_type".to_owned(), json!(brim_type));
        settings.insert("bed_exclude_volume_mode".to_owned(), json!("per_extruder"));
        settings.insert("extruder_bed_exclude_volumes".to_owned(), json!(["", ""]));
    })
}

fn compare(label: &str, project: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let native = NativeCase::slice_live(&runner, project, label);
    native.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

#[test]
fn empty_outer_and_inner_j1_brim_matches_native_output() {
    compare("travel-gap-outer-inner-", &j1_empty("outer_and_inner"));
}

#[test]
fn empty_j1_brim_ears_matches_native_output() {
    compare("travel-gap-ears-", &j1_empty("brim_ears"));
}

#[test]
fn empty_single_nozzle_brim_matches_native_output() {
    let project = project_with_settings(ONE_CUBE, |settings| {
        settings.insert("bed_exclude_volume_mode".to_owned(), json!("shared"));
        settings.insert("bed_exclude_volumes".to_owned(), json!(""));
    });
    compare("travel-gap-single-nozzle-", &project);
}
