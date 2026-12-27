use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::{Value, json};

use super::super::cli_no_check::{inventory, run};
use super::{compare, outputs};
use crate::runner::{OrcaRunner, repo_root};

const BASE_PROJECT: &str = "tests/parity/orca_cli_ender3.3mf";
const CONCAVE_L: &[&str] = &["0x0", "200x0", "200x100", "100x100", "100x200", "0x200"];
const CONCAVE_U: &[&str] = &[
    "0x0", "200x0", "200x200", "140x200", "140x80", "60x80", "60x200", "0x200",
];

#[test]
fn concave_u_bar_rotations_avoids_notch_placement() {
    check(
        "u-bar-rot",
        CONCAVE_U,
        ([16.0, 3.0, 0.4], [100.0, 40.0, 2.0]),
        &["--allow-rotations"],
        0,
    );
}

#[test]
fn concave_u_tall_bar_unplaceable_rejected() {
    check(
        "u-tallbar",
        CONCAVE_U,
        ([18.0, 12.0, 0.4], [100.0, 40.0, 2.0]),
        &[],
        -50,
    );
}

#[test]
fn concave_l_bar_unrotated_unplaceable_rejected() {
    check(
        "l-bar",
        CONCAVE_L,
        ([16.0, 3.0, 0.4], [50.0, 50.0, 2.0]),
        &[],
        -50,
    );
}

#[test]
fn concave_l_rotated_bar_unplaceable_rejected() {
    check(
        "l-rotbar",
        CONCAVE_L,
        ([16.0, 3.0, 0.4], [50.0, 50.0, 2.0]),
        &["--allow-rotations"],
        -50,
    );
}

fn build_project(printable_area: &[&str], (scale, pos): ([f64; 3], [f64; 3])) -> Vec<u8> {
    let source_bytes = fs::read(repo_root().join(BASE_PROJECT)).unwrap();
    let mut source = zip::ZipArchive::new(Cursor::new(source_bytes)).unwrap();
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let transform = format!(
        "transform=\"{} 0 0 0 {} 0 0 0 {} {} {} {}\" printable=\"1\"",
        scale[0], scale[1], scale[2], pos[0], pos[1], pos[2]
    );
    for index in 0..source.len() {
        let mut entry = source.by_index(index).unwrap();
        let name = entry.name().to_owned();
        if name == "Metadata/project_settings.config" {
            let mut text = String::new();
            entry.read_to_string(&mut text).unwrap();
            let mut cfg: Value = serde_json::from_str(&text).unwrap();
            cfg["printable_area"] = json!(printable_area);
            out.start_file(&name, zip::write::SimpleFileOptions::default())
                .unwrap();
            out.write_all(&serde_json::to_vec_pretty(&cfg).unwrap())
                .unwrap();
        } else if name == "3D/3dmodel.model" {
            let mut xml = String::new();
            entry.read_to_string(&mut xml).unwrap();
            let old = "transform=\"1 0 0 0 1 0 0 0 1 110 110 5\" printable=\"1\" auto_drop=\"1\"";
            assert_eq!(xml.matches(old).count(), 1);
            out.start_file(&name, zip::write::SimpleFileOptions::default())
                .unwrap();
            out.write_all(xml.replace(old, &transform).as_bytes())
                .unwrap();
        } else {
            out.raw_copy_file(entry).unwrap();
        }
    }
    out.finish().unwrap().into_inner()
}

fn check(
    label: &str,
    printable_area: &[&str],
    pose: ([f64; 3], [f64; 3]),
    extra: &[&str],
    expected_return_code: i32,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join(format!("concave-arrange-{label}"));
    fs::create_dir_all(&root).unwrap();
    let input = root.join("input.3mf");
    fs::write(&input, build_project(printable_area, pose)).unwrap();
    let args: Vec<OsString> = ["--arrange", "1", "--slice", "0", "--outputdir", "out"]
        .into_iter()
        .chain(extra.iter().copied())
        .map(OsString::from)
        .chain([input.into_os_string()])
        .collect();

    let native = run(runner.bin(), &root, "native", &args);
    let actual = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &args);
    let names: &[&str] = if expected_return_code == 0 {
        &["plate_1.gcode"]
    } else {
        &[]
    };
    let expected = outputs(&root.join("native/cwd"), true, names);
    let report: Value = serde_json::from_slice(&expected.1).unwrap();
    assert_eq!(report["return_code"], expected_return_code, "{root:?}");
    assert_eq!(
        native.status.code(),
        Some(expected_return_code.rem_euclid(256)),
        "{root:?}"
    );
    assert_eq!(actual.status.code(), native.status.code(), "{root:?}");
    assert_eq!(actual.stderr, native.stderr, "{root:?}");
    assert_eq!(
        inventory(&root.join("ares/cwd/out")),
        inventory(&root.join("native/cwd/out")),
        "{root:?}"
    );
    compare(
        &expected,
        &outputs(&root.join("ares/cwd"), true, names),
        false,
        &root,
    );
}
