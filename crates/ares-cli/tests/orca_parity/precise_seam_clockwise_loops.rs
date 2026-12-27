//! `SeamPlacer.cpp:524-533,676-681`: precise-seam candidate polygons normalize
//! before clockwise orientation on outer walls, holes, and multi-path loops.

use std::io::{Cursor, Read, Write};

use ares_core::GenerationMetadata;
use serde_json::{Map, Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::runner::{OrcaRunner, native_api_cli::NativeCase};

const NEUTRAL: &[u8] =
    include_bytes!("../../../../tests/parity/saved-precise-seam-volumes/neutral.3mf");
const TWO_HOLES: &[u8] = include_bytes!("../../../../tests/parity/outer-only-brim/two-holes.3mf");
const OVERHANG: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-overhang-reference-flow/overhang-speed-off.3mf");

fn patch_settings(source: &[u8], direction: &str) -> Vec<u8> {
    let mut reader = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut entry = reader.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
            config.insert("wall_direction".to_owned(), json!(direction));
            config.insert("seam_position".to_owned(), json!("aligned"));
            bytes = serde_json::to_vec(&config).unwrap();
        }
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn insert_neutral_modifier(source: &[u8]) -> Vec<u8> {
    let mut neutral = ZipArchive::new(Cursor::new(NEUTRAL)).unwrap();
    let mut modifier = Vec::new();
    neutral
        .by_name("3D/Objects/two-region-prism_1.model")
        .unwrap()
        .read_to_end(&mut modifier)
        .unwrap();
    drop(neutral);
    let mut reader = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let component = "<component p:path=\"/3D/Objects/modifier.model\" objectid=\"3\" transform=\"20 0 0 0 20 0 0 0 20 0 0 0\"/>";
    let relationship = "<Relationship Target=\"/3D/Objects/modifier.model\" Id=\"rel-mod\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>";
    let part = "<part id=\"3\" subtype=\"modifier_part\"><metadata key=\"precise_seam_type\" value=\"precise_seam_neutral\"/><metadata key=\"name\" value=\"modifier\"/><metadata key=\"matrix\" value=\"20 0 0 0 0 20 0 0 0 0 20 0 0 0 0 1\"/></part>";
    for index in 0..reader.len() {
        let mut entry = reader.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "3D/3dmodel.model" {
            let text = String::from_utf8(bytes).unwrap();
            bytes = text
                .replacen("</components>", &format!("{component}</components>"), 1)
                .into_bytes();
        } else if name == "3D/_rels/3dmodel.model.rels" {
            let text = String::from_utf8(bytes).unwrap();
            bytes = text
                .replacen(
                    "</Relationships>",
                    &format!("{relationship}</Relationships>"),
                    1,
                )
                .into_bytes();
        } else if name == "Metadata/model_settings.config" {
            let text = String::from_utf8(bytes).unwrap();
            bytes = text
                .replacen("</object>", &format!("{part}</object>"), 1)
                .into_bytes();
        }
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer
        .start_file("3D/Objects/modifier.model", SimpleFileOptions::default())
        .unwrap();
    writer.write_all(&modifier).unwrap();
    writer.finish().unwrap().into_inner()
}

fn check(label: &str, project: &[u8], direction: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patch_settings(project, direction);
    let case = NativeCase::slice(
        &runner,
        &project,
        &format!("precise-cw-{label}-{direction}-"),
    );
    case.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

#[test]
fn precise_seam_outer_wall_direction_matches_native() {
    for direction in ["cw", "ccw", "auto"] {
        check("outer", NEUTRAL, direction);
    }
}

#[test]
fn precise_seam_hole_wall_direction_matches_native() {
    let project = insert_neutral_modifier(TWO_HOLES);
    for direction in ["cw", "ccw", "auto"] {
        check("hole", &project, direction);
    }
}

#[test]
fn precise_seam_multi_path_loop_direction_matches_native() {
    let project = insert_neutral_modifier(OVERHANG);
    for direction in ["cw", "ccw", "auto"] {
        check("multi", &project, direction);
    }
}
