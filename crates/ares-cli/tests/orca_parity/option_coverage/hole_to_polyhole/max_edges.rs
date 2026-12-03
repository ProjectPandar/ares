//! PrintObject.cpp:209–212,282–285,332: cap the circumscribed hole wall.
use crate::runner::{OrcaRunner, application, native_api_cli::NativeCase};
use ares_core::GenerationMetadata;
use serde_json::Value;
use std::io::{Cursor, Write};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const BASE: &[u8] =
    include_bytes!("../../../../../../tests/parity/hole-to-polyhole/untwisted-fine-radius.3mf");

fn project(cap: &str) -> Vec<u8> {
    let mut settings = application::settings(BASE).unwrap();
    settings.extend(
        [
            ("hole_to_polyhole", "1"),
            ("hole_to_polyhole_twisted", "0"),
            ("hole_to_polyhole_max_edges", cap),
        ]
        .map(|(key, value)| (key.to_owned(), Value::from(value))),
    );
    let mut input = ZipArchive::new(Cursor::new(BASE)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let entry = input.by_index(index).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            output
                .start_file(entry.name(), SimpleFileOptions::default())
                .unwrap();
            output
                .write_all(&serde_json::to_vec(&settings).unwrap())
                .unwrap();
        } else {
            output.raw_copy_file(entry).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}

fn check(label: &str, cap: &str, wall_segments: usize) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let native = NativeCase::slice_live(&runner, &project(cap), label);
    // The hole prints first; the first retract separates it from the outside wall.
    let (_, outer_walls) = native.native.split_once("\n;TYPE:Outer wall\n").unwrap();
    let (hole, _) = outer_walls.split_once("\nG1 E-").unwrap();
    assert_eq!(
        hole.lines()
            .filter(|line| line.starts_with("G1 X") && line.contains(" E"))
            .count(),
        wall_segments,
        "Native extrusion segments along the first hole wall: {:?}",
        native.root
    );
    native.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

#[test]
fn default_polyhole_max_edges_keeps_the_calculated_count() {
    check("polyhole-max-edges-default-", "50", 42);
}

#[test]
fn polyhole_max_edges_limits_the_hole_wall_to_six_segments() {
    check("polyhole-max-edges-six-", "6", 6);
}
