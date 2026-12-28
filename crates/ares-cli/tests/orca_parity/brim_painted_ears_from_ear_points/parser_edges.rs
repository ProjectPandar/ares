//! `Metadata/brim_ear_points.txt` version and delimiter parsing parity
//! (`bbs_3mf.cpp:3128-3158`).

use std::fs;
use std::io::{Cursor, Read, Write};
use std::process::Command;

use serde_json::json;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::runner::{OrcaRunner, stages};

const ROTATED_PAINTED: &[u8] =
    include_bytes!("../../../../../tests/parity/painted-brim-rotated-instance/rotated-painted.3mf");

fn replace_brim_points(base: &[u8], brim_points: &str) -> Vec<u8> {
    let mut reader = ZipArchive::new(Cursor::new(base)).unwrap();
    let mut out = Cursor::new(Vec::new());
    let mut writer = ZipWriter::new(&mut out);
    let options = SimpleFileOptions::default();
    for index in 0..reader.len() {
        let mut entry = reader.by_index(index).unwrap();
        let name = entry.name().to_owned();
        if name == "Metadata/brim_ear_points.txt" {
            continue;
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).unwrap();
        writer.start_file(&name, options).unwrap();
        writer.write_all(&bytes).unwrap();
    }
    writer
        .start_file("Metadata/brim_ear_points.txt", options)
        .unwrap();
    writer.write_all(brim_points.as_bytes()).unwrap();
    writer.finish().unwrap();
    out.into_inner()
}

fn assert_slice_parity(label: &str, brim_points: &str, expect_brim: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = replace_brim_points(ROTATED_PAINTED, brim_points);
    let root = crate::artifacts::root_from_env().unwrap();
    let directory = tempfile::Builder::new()
        .prefix(&format!("{label}-"))
        .tempdir_in(&root)
        .unwrap()
        .keep();
    let path = directory.join("input.3mf");
    let output = directory.join("orca");
    fs::write(&path, &input).unwrap();
    fs::create_dir(&output).unwrap();
    let args = [
        "--slice".to_owned(),
        "0".to_owned(),
        "--outputdir".to_owned(),
        output.to_str().unwrap().to_owned(),
        path.to_str().unwrap().to_owned(),
    ];
    stages::run(
        runner.bin(),
        args.iter().cloned(),
        stages::Stage::Slice,
        &directory,
    )
    .unwrap();
    let reference = fs::read(output.join("plate_1.gcode")).unwrap();
    let has_brim = std::str::from_utf8(&reference)
        .unwrap()
        .contains(";TYPE:Brim\n");
    assert_eq!(has_brim, expect_brim, "Native brim expectation for {label}");
    let outcome = crate::artifacts::compare(
        &root,
        label,
        Ok(&input),
        Ok(&reference),
        json!({
            "kind": "brim_ear_points_parser_native",
            "native_command_directory": directory,
            "source": "bbs_3mf.cpp:3128-3158",
        }),
    )
    .unwrap();
    assert_eq!(
        outcome.status, "PASS",
        "{}; {:?}",
        outcome.detail, outcome.artifacts
    );
}

#[test]
fn extra_pipe_delimiter_record_is_skipped_like_native() {
    assert_slice_parity(
        "brim-ear-extra-pipe",
        "brim_points_format_version=0\nobject_id=1|0 -5 -5 4|extra\n",
        false,
    );
}

#[test]
fn extra_equals_delimiter_record_is_skipped_like_native() {
    assert_slice_parity(
        "brim-ear-extra-eq",
        "brim_points_format_version=0\nobject_id=1=2|0 -5 -5 4\n",
        false,
    );
}

#[test]
fn non_numeric_version_header_fails_load_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let input = replace_brim_points(
        ROTATED_PAINTED,
        "brim_points_format_version=abc\nobject_id=1|0 -5 -5 4\n",
    );
    let root = crate::artifacts::root_from_env().unwrap();
    let directory = tempfile::Builder::new()
        .prefix("brim-ear-bad-ver-")
        .tempdir_in(&root)
        .unwrap()
        .keep();
    let path = directory.join("input.3mf");
    let native_out = directory.join("orca");
    let ares_out = directory.join("ares");
    fs::write(&path, &input).unwrap();
    fs::create_dir(&native_out).unwrap();
    fs::create_dir(&ares_out).unwrap();

    let native_status = crate::runner::native_command::output(
        Command::new(runner.bin()).current_dir(&directory).args([
            "--slice",
            "0",
            "--outputdir",
            native_out.to_str().unwrap(),
            path.to_str().unwrap(),
        ]),
    );
    assert_eq!(
        native_status.status.code(),
        Some(250),
        "Native must reject non-numeric brim_points_format_version with exit 250"
    );

    let ares_status = Command::new(env!("CARGO_BIN_EXE_ares"))
        .args([
            "--slice",
            "0",
            "--outputdir",
            ares_out.to_str().unwrap(),
            path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(
        ares_status.status.code(),
        native_status.status.code(),
        "Ares exit code must match Native on non-numeric brim_points_format_version; stderr={}",
        String::from_utf8_lossy(&ares_status.stderr),
    );
}

#[test]
fn crlf_version_header_preserves_painted_brim_like_native() {
    assert_slice_parity(
        "brim-ear-crlf-ver",
        "brim_points_format_version=0\r\nobject_id=1|0 -5 -5 4\r\n",
        true,
    );
}
