#![cfg(target_os = "linux")]

//! AvoidCrossingPerimeters.cpp:1138-1152: union top surfaces before inset.

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::Value;
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{case_support::cli_no_check::run, runner::OrcaRunner};

const BASE: &[u8] = include_bytes!("../../../../tests/parity/bbl-eager-enforce/all-surfaces.3mf");

fn patched() -> Vec<u8> {
    let mut reader = ZipArchive::new(Cursor::new(BASE)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..reader.len() {
        let mut entry = reader.by_index(index).unwrap();
        let name = entry.name().to_owned();
        let mut data = Vec::new();
        entry.read_to_end(&mut data).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut cfg: Value = serde_json::from_slice(&data).unwrap();
            cfg["reduce_crossing_wall"] = Value::String("1".into());
            data = serde_json::to_vec(&cfg).unwrap();
        }
        writer
            .start_file(name, SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&data).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

#[test]
fn touching_top_surfaces_are_united_before_avoid_crossing_inset() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("avoid-crossing-top-surface-union-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    fs::write(&input, patched()).unwrap();
    let argv: Vec<OsString> = vec![
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.into_os_string(),
    ];
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.status.code(), Some(0), "{root:?}");
    let native_gcode = fs::read_to_string(root.join("native/cwd/out/plate_1.gcode")).unwrap();
    let ares_gcode = fs::read_to_string(root.join("ares/cwd/out/plate_1.gcode")).unwrap();
    assert!(
        native_gcode.contains("G1 X132.79 Y130.79 Z10.4"),
        "{root:?}"
    );
    assert!(ares_gcode.contains("G1 X132.79 Y130.79 Z10.4"), "{root:?}");
    assert!(
        !ares_gcode.contains("G1 X127.756 Y130.281 Z10.4"),
        "{root:?}"
    );
}
