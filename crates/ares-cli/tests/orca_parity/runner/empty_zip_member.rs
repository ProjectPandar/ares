use std::{fs, io::Cursor};

use ares_core::{ConfigOverrides, GenerationMetadata, SliceError, SlicerContext};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{OrcaRunner, application, native_api_cli::NativeCase};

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
fn three_mf_with_directory_zip_member_matches_native_gcode() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let native = NativeCase::slice_live(&runner, &with_member("3D/"), "3mf-directory-zip-member-");
    native.compare(GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0));
}

#[test]
fn three_mf_with_traversal_member_is_rejected() {
    let project = with_member("../unused.txt");
    let root = tempfile::Builder::new()
        .prefix("3mf-traversal-zip-member-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    let output = root.join("ares.cli.gcode");
    fs::write(&input, &project).unwrap();
    let api = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(application::slice_project_plate_validated(
            &project,
            GenerationMetadata::deterministic(2026, 8, 27, 0, 0, 0),
            None,
            &ConfigOverrides::default(),
            SlicerContext::new(0),
        ));
    let cli = application::cli_command()
        .args(["slice", "-o"])
        .arg(&output)
        .arg(&input)
        .output()
        .unwrap();
    let error = "entry 0 has an invalid package path";
    fs::write(root.join("ares.api.result"), format!("{api:?}\n")).unwrap();
    fs::write(root.join("ares.cli.stderr"), &cli.stderr).unwrap();
    assert!(
        matches!(api, Err(SliceError::InvalidInput(message)) if message.contains(error)),
        "API rejection at {root:?}"
    );
    assert_eq!(cli.status.code(), Some(1), "CLI rejection at {root:?}");
    assert!(String::from_utf8_lossy(&cli.stderr).contains(error));
    assert!(!output.exists());
}
