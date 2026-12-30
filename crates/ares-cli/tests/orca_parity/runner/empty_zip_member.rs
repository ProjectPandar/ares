use std::io::Cursor;

use ares_core::GenerationMetadata;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{OrcaRunner, native_api_cli::NativeCase};

const PROJECT: &[u8] =
    include_bytes!("../../../../../tests/parity/validation/kobra3-centered/0.4-outer-only.3mf");

fn with_member(name: &str) -> Vec<u8> {
    let mut source = ZipArchive::new(Cursor::new(PROJECT)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    output
        .start_file(name, SimpleFileOptions::default())
        .unwrap();
    for index in 0..source.len() {
        output
            .raw_copy_file(source.by_index_raw(index).unwrap())
            .unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn three_mf_with_unnamed_zip_member_matches_native_gcode() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let native = NativeCase::slice_live(&runner, &with_member(""), "3mf-unnamed-zip-member-");
    native.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

#[test]
fn three_mf_with_traversal_members_matches_native_gcode() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for name in ["../unused.txt", "Auxiliaries/../../unused.txt"] {
        let native =
            NativeCase::slice_live(&runner, &with_member(name), "3mf-traversal-zip-member-");
        native.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
    }
}
