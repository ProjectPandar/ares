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
const QIDI_XPLUS5_MACHINE: &str =
    "OrcaSlicer/resources/profiles/Qidi/machine/Qidi X-Plus 5 0.4 nozzle.json";
const ARTILLERY_M1_MACHINE: &str =
    "OrcaSlicer/resources/profiles/Artillery/machine/Artillery M1 Pro 0.2 nozzle.json";

const CONCAVE_L: &[&str] = &["0x0", "200x0", "200x100", "100x100", "100x200", "0x200"];
const CONCAVE_L_CW: &[&str] = &["0x200", "100x200", "100x100", "200x100", "200x0", "0x0"];
const CONCAVE_L_NEG: &[&str] = &["-100x-100", "100x-100", "100x0", "0x0", "0x100", "-100x100"];
const CONCAVE_U: &[&str] = &[
    "0x0", "200x0", "200x200", "140x200", "140x80", "60x80", "60x200", "0x200",
];

#[test]
fn qidi_five_point_rect_outside_rejected() {
    let area = profile_printable_area(QIDI_XPLUS5_MACHINE);
    check(
        "qidi-outside",
        &area,
        None,
        ([1.0, 1.0, 1.0], [400.0, 100.0, 5.0]),
        -50,
    );
}

#[test]
fn qidi_five_point_rect_colliding_rejected() {
    let area = profile_printable_area(QIDI_XPLUS5_MACHINE);
    check(
        "qidi-colliding",
        &area,
        None,
        ([1.0, 1.0, 1.0], [320.0, 160.0, 5.0]),
        -50,
    );
}

#[test]
fn qidi_five_point_rect_too_tall_rejected() {
    let area = profile_printable_area(QIDI_XPLUS5_MACHINE);
    check(
        "qidi-too-tall",
        &area,
        Some("10"),
        ([1.0, 1.0, 3.0], [160.0, 160.0, 15.0]),
        -50,
    );
}

#[test]
fn artillery_custom_bed_edge_rejected() {
    let area = profile_printable_area(ARTILLERY_M1_MACHINE);
    check(
        "artillery-edge",
        &area,
        None,
        ([2.0, 2.0, 0.4], [20.0, 5.0, 2.0]),
        -50,
    );
}

#[test]
fn artillery_custom_bed_outside_rejected() {
    let area = profile_printable_area(ARTILLERY_M1_MACHINE);
    check(
        "artillery-outside",
        &area,
        None,
        ([1.0, 1.0, 1.0], [320.0, 320.0, 5.0]),
        -50,
    );
}

#[test]
fn artillery_custom_bed_sunken_rejected() {
    let area = profile_printable_area(ARTILLERY_M1_MACHINE);
    check(
        "artillery-sunken",
        &area,
        None,
        ([1.0, 1.0, 1.0], [130.0, 130.0, -10.0]),
        -50,
    );
}

#[test]
fn artillery_custom_bed_too_tall_rejected() {
    let area = profile_printable_area(ARTILLERY_M1_MACHINE);
    check(
        "artillery-too-tall",
        &area,
        Some("10"),
        ([1.0, 1.0, 3.0], [130.0, 130.0, 15.0]),
        -50,
    );
}

#[test]
fn concave_l_cutout_rejected_ccw_cw_and_negative_origin() {
    check(
        "concave-l-ccw",
        &strings(CONCAVE_L),
        None,
        ([1.0, 1.0, 1.0], [150.0, 150.0, 5.0]),
        -50,
    );
    check(
        "concave-l-cw",
        &strings(CONCAVE_L_CW),
        None,
        ([1.0, 1.0, 1.0], [150.0, 150.0, 5.0]),
        -50,
    );
    check(
        "concave-l-neg",
        &strings(CONCAVE_L_NEG),
        None,
        ([1.0, 1.0, 1.0], [50.0, 50.0, 5.0]),
        -50,
    );
}

#[test]
fn concave_l_outside_sunken_and_too_tall_rejected() {
    let area = strings(CONCAVE_L);
    check(
        "concave-l-outside",
        &area,
        None,
        ([1.0, 1.0, 1.0], [250.0, 50.0, 5.0]),
        -50,
    );
    check(
        "concave-l-sunken",
        &area,
        None,
        ([1.0, 1.0, 1.0], [50.0, 50.0, -10.0]),
        -50,
    );
    check(
        "concave-l-partial-sunk",
        &area,
        None,
        ([1.0, 1.0, 1.0], [150.0, 150.0, -1.0]),
        -50,
    );
    check(
        "concave-l-too-tall",
        &area,
        Some("10"),
        ([1.0, 1.0, 3.0], [50.0, 50.0, 15.0]),
        -50,
    );
}

#[test]
fn concave_u_cutout_inside_convex_hull_slices() {
    check(
        "concave-u-hull",
        &strings(CONCAVE_U),
        None,
        ([1.0, 1.0, 1.0], [100.0, 150.0, 5.0]),
        0,
    );
}

fn strings(points: &[&str]) -> Vec<String> {
    points.iter().map(|&point| point.to_owned()).collect()
}

fn profile_printable_area(relative_path: &str) -> Vec<String> {
    let raw = fs::read_to_string(repo_root().join(relative_path)).unwrap();
    let json: Value = serde_json::from_str(&raw).unwrap();
    json["printable_area"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry.as_str().unwrap().to_owned())
        .collect()
}

fn build_project(
    printable_area: &[String],
    printable_height: Option<&str>,
    (scale, pos): ([f64; 3], [f64; 3]),
) -> Vec<u8> {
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
            if let Some(height) = printable_height {
                cfg["printable_height"] = json!(height);
            }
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
    printable_area: &[String],
    printable_height: Option<&str>,
    pose: ([f64; 3], [f64; 3]),
    expected_return_code: i32,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join(format!("custom-bed-volume-{label}"));
    fs::create_dir_all(&root).unwrap();
    let input = root.join("input.3mf");
    fs::write(
        &input,
        build_project(printable_area, printable_height, pose),
    )
    .unwrap();
    let args: Vec<OsString> = ["--arrange", "0", "--slice", "0", "--outputdir", "out"]
        .into_iter()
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
