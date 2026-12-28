//! `CoolingBuffer.cpp:402-516,808-823` and `FanMover.cpp:270-430`:
//! zero feedrate moves contribute infinite time to layer cooling and delayed
//! fan placement.

use std::io::{Cursor, Read, Write};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{
    OrcaRunner,
    runner::{native_api_cli::NativeCase, repo_root},
};

fn rewrite_settings(source: &[u8], changes: &[(&str, Value)]) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if entry.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            for (key, value) in changes {
                settings[*key] = value.clone();
            }
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        writer.start_file(entry.name(), options).unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

fn check(label: &str, fixture: &str, changes: &[(&str, Value)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let source = std::fs::read(repo_root().join(fixture)).unwrap();
    let project = rewrite_settings(&source, changes);
    let case = NativeCase::slice(&runner, &project, &format!("zero-feedrate-{label}-"));
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 12, 28, 0, 0, 0,
    ));
}

#[test]
fn zero_retraction_with_fan_max_speed_matches_native() {
    check(
        "fan-max",
        "tests/parity/shared-mesh-centering/minus-one-fresh.3mf",
        &[
            ("retraction_speed", json!(["0"])),
            ("fan_max_speed", json!(["50"])),
        ],
    );
}

#[test]
fn zero_retraction_fan_mover_matches_native() {
    check(
        "fan-mover",
        "tests/parity/fan-mover-axis-role/s-comment-custom.3mf",
        &[("retraction_speed", json!(["0"]))],
    );
}
