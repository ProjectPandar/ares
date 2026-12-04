use std::{
    fs,
    io::{Cursor, Read as _, Write as _},
    path::PathBuf,
};

use ares_core::{
    ConfigOverrides, GenerationMetadata, SlicerContext, slice_project_plate_processed,
};
use serde_json::json;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

pub const NAME: &str = "Ares Rust Starter";
pub const UUID: &str = "25d3a2e0-84b9-4f9e-b447-dc3602adeec1";
pub const CAPABILITY: &str = "ares-rust-starter";

pub fn project(selected: bool, tag: Option<i64>) -> Vec<u8> {
    let seed = include_bytes!("../../../../tests/parity/mesh-edge-pairing/cube-control.3mf");
    let mut source = ZipArchive::new(Cursor::new(seed)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            bytes = settings(&bytes, selected, tag);
        }
        output
            .start_file(entry.name(), SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn settings(source: &[u8], selected: bool, tag: Option<i64>) -> Vec<u8> {
    let mut settings: serde_json::Value = serde_json::from_slice(source).unwrap();
    settings["plugins"] = json!([format!("{NAME};{UUID};{CAPABILITY}")]);
    settings["slicing_pipeline_plugin"] = if selected {
        json!([CAPABILITY])
    } else {
        json!([])
    };
    let overrides = tag.map_or_else(
        || json!([]),
        |tag| {
            json!([{
                "plugin_key": UUID,
                "capability": CAPABILITY,
                "capability_type": "slicing-pipeline",
                "plugin_version": "0.0.0",
                "cap_config": { "tag": tag },
            }])
        },
    );
    settings["print_plugin_config_overrides"] = json!(overrides.to_string());
    serde_json::to_vec(&settings).unwrap()
}

pub async fn export(project: &[u8], context: SlicerContext<'_>) -> Vec<u8> {
    slice_project_plate_processed(
        project,
        GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
        None,
        &ConfigOverrides::default(),
        context,
    )
    .await
    .expect("the starter project must slice successfully")
    .gcode
}

pub fn retain(case: &str, name: &str, bytes: &[u8]) {
    if let Some(root) = std::env::var_os("ARES_RUST_STARTER_TEST_ARTIFACTS") {
        let path = PathBuf::from(root).join(case);
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join(name), bytes).unwrap();
    }
}
