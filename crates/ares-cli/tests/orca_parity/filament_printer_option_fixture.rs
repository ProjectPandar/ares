//! Shared fixture editing and whole-output comparison for filament/printer option parity rows.

use std::io::{Cursor, Read, Write};

use serde_json::Value;

use crate::{OrcaRunner, runner::native_api_cli::NativeCase};

pub(crate) fn edit_config(project: &[u8], edits: &[(&str, Value)]) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(Cursor::new(project)).unwrap();
    let mut entries = Vec::with_capacity(archive.len());
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            let map = settings.as_object_mut().unwrap();
            for (key, value) in edits {
                map.insert((*key).to_owned(), value.clone());
            }
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        entries.push((name, bytes));
    }
    let mut out = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut out);
        for (name, bytes) in entries {
            writer
                .start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(&bytes).unwrap();
        }
        writer.finish().unwrap();
    }
    out.into_inner()
}

pub(crate) fn compare_project(prefix: &str, project: &[u8]) {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let case = NativeCase::slice_live(&runner, project, prefix);
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 8, 27, 0, 0, 0,
    ));
}

pub(crate) fn compare_edited(prefix: &str, project: &[u8], edits: &[(&str, Value)]) {
    compare_project(prefix, &edit_config(project, edits));
}

pub(crate) fn compare_with_options(prefix: &str, project: &[u8], options: &[&str]) -> NativeCase {
    let runner = OrcaRunner::from_env().unwrap().unwrap();
    let case = NativeCase::slice_live_with_override(
        &runner,
        project,
        prefix,
        options,
        ares_core::ConfigOverrides::default(),
    );
    case.compare(ares_core::GenerationMetadata::deterministic(
        2026, 8, 27, 0, 0, 0,
    ));
    case
}

pub(crate) fn statistics_match(mut native: Value, mut ares: Value, root: &std::path::Path) {
    native.as_object_mut().unwrap().remove("generator");
    ares.as_object_mut().unwrap().remove("generator");
    assert_eq!(ares, native, "statistics differ at {root:?}");
}
