use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use super::{compare_sliced_archives, invoke, read_members};
use crate::{OrcaRunner, native_wall_clock::result_comparison_bytes, runner::repo_root};

const FIXTURE: &str = "tests/parity/custom-gcode-overview/two-plates.3mf";
pub(super) const UNSLICED_FIXTURE: &str = "tests/parity/filament-map-length/x1c-cube-too-long.3mf";
const ARCHIVE: &str = "exported.3mf";

#[test]
fn saved_slice_float_vector_matches_native() {
    let pair = run_pair(&[
        "--debug",
        "0",
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--filament-density",
        "1.4",
        "saved.3mf",
    ]);
    compare_report(&pair.native, &pair.ares, true);
    compare_gcode(
        &pair.native.join("out/plate_1.gcode"),
        &pair.ares.join("out/plate_1.gcode"),
        "; filament_density = 1.4",
    );
}

#[test]
fn saved_slice_float_vector_preserves_all_plate_selection() {
    for selector in ["0", "2"] {
        let pair = run_pair(&[
            "--debug",
            "0",
            "--slice",
            selector,
            "--export-3mf",
            ARCHIVE,
            "--filament-density",
            "1.4",
            "saved.3mf",
        ]);
        compare_report(&pair.native, &pair.ares, false);
        assert_archive_settings(
            &pair.native.join(ARCHIVE),
            "filament_density",
            json!(["1.4"]),
        );
        assert_archive_settings(&pair.ares.join(ARCHIVE), "filament_density", json!(["1.4"]));
        compare_sliced_archives(&pair.native.join(ARCHIVE), &pair.ares.join(ARCHIVE));
    }
}

#[test]
fn saved_sliced_export_float_vector_matches_native() {
    let pair = run_pair(&[
        "--debug",
        "0",
        "--slice",
        "1",
        "--export-3mf",
        ARCHIVE,
        "--filament-density",
        "1.4",
        "saved.3mf",
    ]);
    compare_report(&pair.native, &pair.ares, false);
    assert_archive_settings(
        &pair.native.join(ARCHIVE),
        "filament_density",
        json!(["1.4"]),
    );
    assert_archive_settings(&pair.ares.join(ARCHIVE), "filament_density", json!(["1.4"]));
    compare_sliced_archives(&pair.native.join(ARCHIVE), &pair.ares.join(ARCHIVE));
}

#[test]
fn saved_sliced_export_integer_vector_matches_native() {
    let pair = run_pair(&[
        "--debug",
        "0",
        "--slice",
        "1",
        "--export-3mf",
        ARCHIVE,
        "--nozzle-temperature",
        "215",
        "saved.3mf",
    ]);
    compare_report(&pair.native, &pair.ares, false);
    assert_archive_settings(
        &pair.native.join(ARCHIVE),
        "nozzle_temperature",
        json!(["215"]),
    );
    assert_archive_settings(
        &pair.ares.join(ARCHIVE),
        "nozzle_temperature",
        json!(["215"]),
    );
    compare_sliced_archives(&pair.native.join(ARCHIVE), &pair.ares.join(ARCHIVE));
}

#[test]
fn saved_unsliced_export_float_vector_matches_native() {
    let pair = run_pair_with_fixture(
        &[
            "--debug",
            "0",
            "--export-3mf",
            ARCHIVE,
            "--filament-density",
            "1.4",
            "saved.3mf",
        ],
        UNSLICED_FIXTURE,
    );
    compare_report(&pair.native, &pair.ares, false);
    assert_archive_settings(
        &pair.native.join(ARCHIVE),
        "filament_density",
        json!(["1.4"]),
    );
    assert_archive_settings(&pair.ares.join(ARCHIVE), "filament_density", json!(["1.4"]));
}

#[test]
fn saved_slice_scalar_float_matches_native() {
    let pair = run_pair(&[
        "--debug",
        "0",
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--layer-height",
        "0.3",
        "saved.3mf",
    ]);
    compare_report(&pair.native, &pair.ares, true);
    compare_gcode(
        &pair.native.join("out/plate_1.gcode"),
        &pair.ares.join("out/plate_1.gcode"),
        "; layer_height = 0.3",
    );
}

#[test]
fn saved_slice_scalar_float_attached_matches_native() {
    let pair = run_pair(&[
        "--debug",
        "0",
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--layer-height=0.3",
        "saved.3mf",
    ]);
    compare_report(&pair.native, &pair.ares, true);
    compare_gcode(
        &pair.native.join("out/plate_1.gcode"),
        &pair.ares.join("out/plate_1.gcode"),
        "; layer_height = 0.3",
    );
}

#[test]
fn saved_slice_scalar_float_repeated_last_wins_matches_native() {
    let pair = run_pair(&[
        "--debug",
        "0",
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--layer-height",
        "0.25",
        "--layer-height",
        "0.3",
        "saved.3mf",
    ]);
    compare_report(&pair.native, &pair.ares, true);
    compare_gcode(
        &pair.native.join("out/plate_1.gcode"),
        &pair.ares.join("out/plate_1.gcode"),
        "; layer_height = 0.3",
    );
}

#[test]
fn saved_slice_scalar_float_omission_matches_native() {
    let pair = run_pair(&[
        "--debug",
        "0",
        "--slice",
        "1",
        "--outputdir",
        "out",
        "saved.3mf",
    ]);
    compare_report(&pair.native, &pair.ares, true);
    compare_gcode(
        &pair.native.join("out/plate_1.gcode"),
        &pair.ares.join("out/plate_1.gcode"),
        "; layer_height = 0.2",
    );
}

pub(super) fn run_saved_slice(extra: &[&str]) -> Pair {
    let mut argv = vec!["--debug", "0", "--slice", "1", "--outputdir", "out"];
    argv.extend_from_slice(extra);
    argv.push("saved.3mf");
    run_pair(&argv)
}

pub(super) fn assert_saved_slice(pair: &Pair, expected: &str) {
    compare_report(&pair.native, &pair.ares, true);
    compare_gcode(
        &pair.native.join("out/plate_1.gcode"),
        &pair.ares.join("out/plate_1.gcode"),
        expected,
    );
}

#[test]
fn saved_slice_scalar_int_matches_native() {
    let pair = run_saved_slice(&["--wall-loops", "3"]);
    assert_saved_slice(&pair, "; wall_loops = 3");
}

#[test]
fn saved_slice_scalar_int_attached_matches_native() {
    let pair = run_saved_slice(&["--wall-loops=3"]);
    assert_saved_slice(&pair, "; wall_loops = 3");
}

#[test]
fn saved_slice_scalar_int_repeated_last_wins_matches_native() {
    let pair = run_saved_slice(&["--wall-loops", "1", "--wall-loops", "3"]);
    assert_saved_slice(&pair, "; wall_loops = 3");
}

#[test]
fn saved_slice_scalar_int_omission_matches_native() {
    let pair = run_saved_slice(&[]);
    assert_saved_slice(&pair, "; wall_loops = 2");
}

#[test]
fn saved_slice_scalar_bool_matches_native() {
    let pair = run_saved_slice(&["--gcode-comments"]);
    assert_saved_slice(&pair, "; gcode_comments = 1");
}

#[test]
fn saved_slice_scalar_bool_attached_true_matches_native() {
    let pair = run_saved_slice(&["--gcode-comments=true"]);
    assert_saved_slice(&pair, "; gcode_comments = 1");
}

#[test]
fn saved_slice_scalar_bool_repeated_last_wins_matches_native() {
    let pair = run_saved_slice(&["--gcode-comments=0", "--gcode-comments=1"]);
    assert_saved_slice(&pair, "; gcode_comments = 1");
}

#[test]
fn saved_slice_scalar_bool_omission_matches_native() {
    let pair = run_saved_slice(&[]);
    assert_saved_slice(&pair, "; gcode_comments = 0");
}

#[test]
fn saved_settings_export_float_vector_matches_native() {
    let pair = run_pair(&[
        "--debug",
        "0",
        "--export-settings=-",
        "--filament-density",
        "1.4",
        "saved.3mf",
    ]);
    let native: Value = serde_json::from_slice(
        &fs::read(pair.native.parent().unwrap().join("stdout.log")).unwrap(),
    )
    .unwrap();
    let ares: Value =
        serde_json::from_slice(&fs::read(pair.ares.parent().unwrap().join("stdout.log")).unwrap())
            .unwrap();
    assert_eq!(native, ares, "effective settings");
    assert_eq!(native["filament_density"], json!(["1.4"]));
}

pub(super) struct Pair {
    pub(super) native: PathBuf,
    pub(super) ares: PathBuf,
}

pub(super) fn run_pair(argv: &[&str]) -> Pair {
    run_pair_with_fixture(argv, FIXTURE)
}

pub(super) fn run_pair_with_fixture(argv: &[&str], fixture_path: &str) -> Pair {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        panic!("Native parity environment is required for saved-route witnesses");
    };
    let root = runner.work_dir();
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    let fixture = repo_root().join(fixture_path);
    for cwd in [&native, &ares] {
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::copy(&fixture, cwd.join("saved.3mf")).unwrap();
    }

    // Native must run before Ares for every witness.
    assert_eq!(
        invoke(runner.bin(), &native, argv),
        Some(0),
        "Native at {native:?}"
    );
    assert_eq!(
        invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, argv),
        Some(0),
        "Ares at {ares:?}"
    );
    Pair { native, ares }
}

pub(super) fn compare_report(native: &Path, ares: &Path, outputdir: bool) {
    let path = if outputdir {
        PathBuf::from("out/result.json")
    } else {
        PathBuf::from("result.json")
    };
    assert_eq!(
        result_comparison_bytes(&fs::read(native.join(&path)).unwrap()),
        result_comparison_bytes(&fs::read(ares.join(&path)).unwrap()),
        "report at {native:?}"
    );
}

fn compare_gcode(native: &Path, ares: &Path, expected: &str) {
    let native = normalize_generator(&fs::read(native).unwrap());
    let ares = normalize_generator(&fs::read(ares).unwrap());
    assert_eq!(native, ares, "G-code at {native:?}");
    assert!(
        String::from_utf8_lossy(&native)
            .lines()
            .any(|line| line == expected),
        "missing {expected:?}"
    );
}

pub(super) fn assert_archive_settings(archive: &Path, key: &str, expected: Value) {
    let members = read_members(archive);
    let settings = members
        .iter()
        .find(|member| member.name == "Metadata/project_settings.config")
        .unwrap();
    let settings: Value = serde_json::from_slice(&settings.bytes).unwrap();
    assert_eq!(settings[key], expected, "{key} in {archive:?}");
}

fn normalize_generator(bytes: &[u8]) -> Vec<u8> {
    bytes
        .split_inclusive(|byte| *byte == b'\n')
        .flat_map(|line| {
            let newline = line.ends_with(b"\n").then_some(&line[line.len() - 1..]);
            let body = newline.map_or(line, |newline| &line[..line.len() - newline.len()]);
            if body.starts_with(b"; generated by ") {
                [
                    b"; generated by <producer> on <timestamp>".as_slice(),
                    newline.unwrap_or_default(),
                ]
                .concat()
            } else {
                line.to_vec()
            }
        })
        .collect()
}
