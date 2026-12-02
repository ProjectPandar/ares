//! Brim.cpp:502–507,581–611: outer-only ears retain the outer branch.
use crate::runner::{OrcaRunner, application, native_api_cli::NativeCase};
use ares_core::GenerationMetadata;
use serde_json::{Value, json};
use std::io::{Cursor, Write};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

const PAINTED_INNER: &[u8] = include_bytes!(
    "../../../../tests/parity/validation/brim_support_and_painted_ears/painted-inner.3mf"
);

fn project(outer_only: &str, auto: bool) -> Vec<u8> {
    let mut settings = application::settings(PAINTED_INNER).unwrap();
    if auto {
        settings.extend(
            json!({
                "brim_type": "brim_ears",
                "brim_ears_detection_length": "1",
                "brim_ears_max_angle": "135",
            })
            .as_object()
            .unwrap()
            .clone(),
        );
    }
    settings.insert("brim_ears_outer_only".to_owned(), Value::from(outer_only));
    let mut input = ZipArchive::new(Cursor::new(PAINTED_INNER)).unwrap();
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

fn check(label: &str, outer_only: &str, auto: bool, has_brim: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let native = NativeCase::slice_live(&runner, &project(outer_only, auto), label);
    assert_eq!(native.native.contains(";TYPE:Brim\n"), has_brim);
    native.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

#[test]
fn default_brim_ears_keep_the_painted_inner_ear() {
    check("brim-ears-painted-default-", "0", false, true);
}

#[test]
fn outer_only_brim_ears_remove_the_painted_inner_ear() {
    check("brim-ears-painted-outer-only-", "1", false, false);
}

#[test]
fn outer_only_brim_ears_keep_the_automatic_outer_ears() {
    check("brim-ears-auto-default-", "0", true, true);
    check("brim-ears-auto-outer-only-", "1", true, true);
}
