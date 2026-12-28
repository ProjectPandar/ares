//! `Support/TreeSupport.cpp:2739-2835`: pointer-keyed hole propagation
//! metadata stops continuing holes after the target hole vector reallocates.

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

#[test]
fn tree_support_propagated_hole_lifetime_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let source = std::fs::read(
        repo_root().join("tests/parity/wall-generator-arachne/x1c-wall-generator-arachne.3mf"),
    )
    .unwrap();
    let project = rewrite_settings(
        &source,
        &[
            ("enable_support", json!("1")),
            ("support_style", json!("tree_strong")),
            ("raft_layers", json!("3")),
        ],
    );
    let case = NativeCase::slice(&runner, &project, "tree-support-hole-lifetime-");
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 12, 28, 0, 0, 0,
    ));
}
