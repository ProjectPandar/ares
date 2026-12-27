//! `Print.cpp:3862-3872`, `Brim.cpp:725-751,963-984`: a filtered brim area
//! still contributes to the first-layer hull even with no emitted paths.

use std::io::{Cursor, Read, Write};

use ares_core::GenerationMetadata;
use serde_json::{Map, Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::runner::{OrcaRunner, native_api_cli::NativeCase};

const WALL_CLASSIC: &[u8] =
    include_bytes!("../../../../tests/parity/thin-gap-j1-seam-embedding/wall-classic.3mf");

fn patch_project(source: &[u8]) -> Vec<u8> {
    let mut reader = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut entry = reader.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut config: Map<String, Value> = serde_json::from_slice(&bytes).unwrap();
            for (key, value) in [
                ("brim_type", json!("brim_ears")),
                ("brim_width", json!("2")),
                ("brim_object_gap", json!("0.2")),
            ] {
                config.insert(key.to_owned(), value);
            }
            let probe = "\n; HULL {first_layer_print_min[0]},{first_layer_print_min[1]},{first_layer_print_max[0]},{first_layer_print_max[1]},{first_layer_print_size[0]},{first_layer_print_size[1]}\n";
            let start = config
                .get("machine_start_gcode")
                .and_then(Value::as_str)
                .unwrap_or_default();
            config.insert(
                "machine_start_gcode".to_owned(),
                json!(format!("{start}{probe}")),
            );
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
fn filtered_brim_area_reaches_header_and_placeholder_hull() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patch_project(WALL_CLASSIC);
    let case = NativeCase::slice(&runner, &project, "brim-empty-hull-");
    let hull = case
        .native
        .lines()
        .find_map(|line| line.strip_prefix("; HULL "))
        .expect("native start-gcode hull probe");
    let values: Vec<f64> = hull
        .split(',')
        .map(|value| value.parse().unwrap())
        .collect();
    assert_eq!(values.len(), 6);
    let (min_x, min_y, max_x, max_y, size_x, size_y) = (
        values[0], values[1], values[2], values[3], values[4], values[5],
    );
    assert!((size_x - (max_x - min_x)).abs() < 0.001);
    assert!((size_y - (max_y - min_y)).abs() < 0.001);
    let header_min_x: f64 = case
        .native
        .lines()
        .find_map(|line| line.strip_prefix("; min_x = "))
        .expect("native min_x header probe")
        .parse()
        .unwrap();
    assert!((header_min_x - min_x).abs() < 0.001);
    assert!(values.iter().all(|value| value.is_finite()));
    case.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}
