//! `ToolOrdering.cpp:2572-2672`: per-object gradient run indices advance only
//! on layers that emit a mixed-color sublayer group.

use std::io::{Cursor, Read, Write};

use ares_core::GenerationMetadata;
use serde_json::{Map, Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::runner::{OrcaRunner, native_api_cli::NativeCase};

const MULTI_GAP: &[u8] =
    include_bytes!("../../../../tests/parity/mixed-filament-runtime/multi-gap-control.3mf");

fn patch_settings(source: &[u8], changes: &[(&str, Value)]) -> Vec<u8> {
    let mut reader = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut entry = reader.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
            for (key, value) in changes {
                config.insert((*key).to_owned(), value.clone());
            }
            bytes = serde_json::to_vec(&config).unwrap();
        }
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

#[test]
fn collapsed_gradient_layer_does_not_advance_per_object_sublayer_ratio() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patch_settings(
        MULTI_GAP,
        &[
            ("enable_prime_tower", json!("0")),
            ("flush_into_infill", json!("0")),
            ("flush_into_objects", json!("0")),
            ("is_infill_first", json!("0")),
            ("flush_into_support", json!("1")),
            ("filament_soluble", json!(["0", "0", "1"])),
            ("sparse_infill_filament_id", json!("3")),
            ("top_surface_filament_id", json!("3")),
        ],
    );
    let case = NativeCase::slice(&runner, &project, "mixed-gradient-collapsed-layer-");
    assert!(
        case.native.contains("; LAYER_HEIGHT: 0.0670345\n"),
        "native gradient sublayer did not retain the expected first-run ratio"
    );
    assert!(
        case.native.contains("G1 Z.587\n"),
        "native gradient sublayer did not reach the expected Z"
    );
    case.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}
