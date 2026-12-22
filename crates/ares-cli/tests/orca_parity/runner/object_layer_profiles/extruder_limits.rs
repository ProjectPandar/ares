//! Slicing.cpp:145-151: object_extruders are 0-based, layer-height limits 1-based.

use std::io::{Cursor, Read, Write};

use ares_core::GenerationMetadata;
use serde_json::json;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::runner::{OrcaRunner, application, native_api_cli::NativeCase};

const BASE: &[u8] = include_bytes!("../../../../../../tests/parity/bbl-type1-tower/enabled.3mf");

fn project() -> Vec<u8> {
    let mut settings = application::settings(BASE).unwrap();
    settings.extend(
        json!({
            "min_layer_height": ["0.08", "0.08"],
            "max_layer_height": ["0.28", "0.32"],
            "layer_height": "0.3",
            "initial_layer_print_height": "0.3",
            "precise_z_height": "1",
            "enable_prime_tower": "0",
            "outer_wall_filament_id": "2",
            "inner_wall_filament_id": "2",
            "sparse_infill_filament_id": "2",
            "internal_solid_filament_id": "2",
            "top_surface_filament_id": "2",
            "bottom_surface_filament_id": "2",
        })
        .as_object()
        .unwrap()
        .clone(),
    );
    let mut input = ZipArchive::new(Cursor::new(BASE)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            output
                .start_file(entry.name(), SimpleFileOptions::default())
                .unwrap();
            output
                .write_all(&serde_json::to_vec(&settings).unwrap())
                .unwrap();
        } else if entry.name() == "Metadata/model_settings.config" {
            let mut text = String::new();
            entry.read_to_string(&mut text).unwrap();
            let text = text.replace(
                "<metadata key=\"extruder\" value=\"1\"/>",
                "<metadata key=\"extruder\" value=\"2\"/>",
            );
            output
                .start_file(entry.name(), SimpleFileOptions::default())
                .unwrap();
            output.write_all(text.as_bytes()).unwrap();
        } else {
            output.raw_copy_file(entry).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn object_on_second_extruder_uses_its_layer_height_limits() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let native = NativeCase::slice_live(&runner, &project(), "extruder-layer-height-limits-");
    let z_heights = native
        .native
        .lines()
        .filter_map(|line| line.strip_prefix("; Z_HEIGHT: "))
        .collect::<Vec<_>>();
    assert_eq!(z_heights.last().copied(), Some("10"));
    assert!(
        !z_heights.contains(&"9.9"),
        "the final five layers grow to the second extruder's 0.32 limit"
    );
    native.compare(GenerationMetadata::deterministic(2026, 12, 22, 0, 0, 0));
}
