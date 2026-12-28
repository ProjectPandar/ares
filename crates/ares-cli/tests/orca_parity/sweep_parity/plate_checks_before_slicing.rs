//! `BuildVolume.cpp:120-190,503-529` (`check_volume_bbox_state_with_extruder_area`)
//! and `OrcaSlicer.cpp:6562-6912`: a head area has no lower Z bound.

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use super::{compare_slice, normal_gcode, temp_root};
use crate::{
    case_support::cli_no_check::{inventory, run},
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const CASES: [(&str, &str); 5] = [
    (
        "h2c-auto-flush-three-pla",
        "tests/parity/filament-group-flush-mechanisms/h2c_auto_flush_three_pla.3mf",
    ),
    (
        "h2c-manual-hybrid-mixed-high-flow",
        "tests/parity/h2c-manual-hybrid/mixed-high-flow.3mf",
    ),
    (
        "h2c-zero-ramming",
        "tests/parity/type1-zero-ramming-wipe-path/h2c-zero.3mf",
    ),
    (
        "h2d-tower-off",
        "tests/parity/type1-nozzle-change-markers/tower-off.3mf",
    ),
    (
        "h2c-outgoing-cross-head",
        "tests/parity/type1-outgoing-retraction/h2c-cross-head.3mf",
    ),
];

#[test]
fn h2c_auto_flush_three_pla_transform_matches_native() {
    check(CASES[0]);
}

#[test]
fn h2c_manual_hybrid_mixed_high_flow_transform_matches_native() {
    check(CASES[1]);
}

#[test]
fn h2c_zero_ramming_transform_matches_native() {
    check(CASES[2]);
}

#[test]
fn h2d_tower_off_transform_matches_native() {
    check(CASES[3]);
}

#[test]
fn h2c_outgoing_cross_head_transform_matches_native() {
    check(CASES[4]);
}

fn check((label, fixture): (&str, &str)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("plate-checks-{label}-"));
    let input = root.join("input.3mf");
    fs::write(&input, fs::read(repo_root().join(fixture)).unwrap()).unwrap();
    let argv: Vec<OsString> = [
        "--scale",
        "1.1",
        "--rotate",
        "15",
        "--slice",
        "0",
        "--outputdir",
        "out",
    ]
    .into_iter()
    .map(OsString::from)
    .chain(std::iter::once(PathBuf::into_os_string(input)))
    .collect();
    compare_slice(&runner, &root, &argv);
}

#[test]
fn firmware_wipe_slice_beyond_plates_validates_config_before_selection() {
    refusal_case(
        "firmware-wipe-slice2",
        "tests/parity/cli-upward-invalid-values/firmware-wipe.3mf",
        &["--slice", "2"],
    );
}

#[test]
fn h2c_dual_slice_beyond_plates_validates_config_before_selection() {
    refusal_case(
        "h2c-dual-slice2",
        "tests/parity/h2c-stock-nozzles/04-06-dual.3mf",
        &["--slice", "2"],
    );
}

#[test]
fn compat17_process_not_compatible_slice_beyond_plates_reports_process_compatibility() {
    refusal_case(
        "compat17-process-not-compatible-slice2",
        "tests/parity/validation/cli-exit/compat17/process-not-compatible.3mf",
        &["--slice", "2"],
    );
}

#[test]
fn process_not_compatible_slice_beyond_plates_reports_process_compatibility() {
    refusal_case(
        "process-not-compatible-slice2",
        "tests/parity/validation/cli-exit/process-not-compatible.3mf",
        &["--slice", "2"],
    );
}

#[test]
fn mixed_short_matrix_scale_half_reports_empty_first_layer() {
    refusal_case(
        "mixed-short-matrix-scale-half",
        "tests/parity/nozzle-reader-clearance/mixed-short-matrix.3mf",
        &["--slice", "0", "--scale", "0.5"],
    );
}

#[test]
fn mixed_short_matrix_scale_two_reports_path_conflict() {
    refusal_case(
        "mixed-short-matrix-scale-two",
        "tests/parity/nozzle-reader-clearance/mixed-short-matrix.3mf",
        &["--slice", "0", "--scale", "2"],
    );
}

fn refusal_case(label: &str, fixture: &str, args: &[&str]) {
    let project = fs::read(repo_root().join(fixture)).unwrap();
    refusal_case_project(label, &project, args);
}

fn refusal_case_project(label: &str, project: &[u8], args: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("plate-refusal-{label}-"));
    let input = root.join("input.3mf");
    fs::write(&input, project).unwrap();
    let argv: Vec<OsString> = args
        .iter()
        .map(OsString::from)
        .chain([
            OsString::from("--outputdir"),
            OsString::from("out"),
            input.into_os_string(),
        ])
        .collect();
    let native = run(runner.bin(), &root, "native", &argv);
    let native_cwd = root.join("native/cwd");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let native_out = native_cwd.join("out");
    let ares_out = ares_cwd.join("out");
    assert_eq!(inventory(&ares_out), inventory(&native_out), "{root:?}");
    let native_report = native_out.join("result.json");
    let ares_report = ares_out.join("result.json");
    assert_eq!(ares_report.exists(), native_report.exists(), "{root:?}");
    if native_report.exists() {
        assert_eq!(
            result_comparison_bytes(&fs::read(&ares_report).unwrap()),
            result_comparison_bytes(&fs::read(&native_report).unwrap()),
            "complete report differs at {root:?}"
        );
    }
}

#[test]
fn ground_largest_picks_first_equal_face_on_beam0() {
    ground_case(
        "beam0",
        "tests/parity/mesh-center-precision/step5.4-beam0.3mf",
    );
}

#[test]
fn ground_largest_picks_first_equal_face_on_beam1() {
    ground_case(
        "beam1",
        "tests/parity/mesh-center-precision/step5.4-beam1.3mf",
    );
}

fn ground_case(label: &str, fixture: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("plate-ground-{label}-"));
    let input = root.join("input.3mf");
    fs::write(&input, fs::read(repo_root().join(fixture)).unwrap()).unwrap();
    let argv: Vec<OsString> = [
        "--slice",
        "0",
        "--ground-largest-face=true",
        "--outputdir",
        "out",
    ]
    .into_iter()
    .map(OsString::from)
    .chain(std::iter::once(input.into_os_string()))
    .collect();
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    let native_cwd = root.join("native/cwd");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let files = |cwd: &Path| {
        inventory(&cwd.join("out"))
            .into_iter()
            .filter(|name| name != "00000.log")
            .collect::<Vec<_>>()
    };
    assert_eq!(files(&ares_cwd), files(&native_cwd), "{root:?}");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "complete report differs at {root:?}"
    );
    assert_eq!(
        normal_gcode(&ares_cwd.join("out/plate_1.gcode")),
        normal_gcode(&native_cwd.join("out/plate_1.gcode")),
        "complete G-code differs at {root:?}"
    );
}

#[test]
fn h2c_dual_scale_transform_matches_native() {
    transform_case("h2c-dual-scale", &["--scale", "1.1"]);
}

#[test]
fn h2c_dual_rotate_x_matches_native() {
    transform_case("h2c-dual-rotate-x", &["--rotate-x", "10"]);
}

#[test]
fn h2c_dual_scale_with_ensure_on_bed_matches_native() {
    transform_case(
        "h2c-dual-scale-ensure-on-bed",
        &["--scale", "1.1", "--ensure-on-bed"],
    );
}

#[test]
fn h2c_dual_model_too_high_for_one_head_matches_native() {
    let project = patched_dual_project();
    refusal_case_project(
        "h2c-dual-too-high-one-head",
        &project,
        &["--slice", "0", "--scale", "1.1"],
    );
}

fn transform_case(label: &str, extra: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root(&format!("plate-transform-{label}-"));
    let input = root.join("input.3mf");
    let source = repo_root().join("tests/parity/h2c-stock-nozzles/06-dual.3mf");
    fs::write(&input, fs::read(source).unwrap()).unwrap();
    let argv: Vec<OsString> = ["--slice", "0"]
        .into_iter()
        .map(OsString::from)
        .chain(extra.iter().map(OsString::from))
        .chain([
            OsString::from("--outputdir"),
            OsString::from("out"),
            input.into_os_string(),
        ])
        .collect();
    compare_slice(&runner, &root, &argv);
}

fn patched_dual_project() -> Vec<u8> {
    let source = fs::read(repo_root().join("tests/parity/h2c-stock-nozzles/06-dual.3mf")).unwrap();
    let mut archive = zip::ZipArchive::new(Cursor::new(source)).unwrap();
    let mut output = Cursor::new(Vec::new());
    {
        let mut writer = zip::ZipWriter::new(&mut output);
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            let name = entry.name().to_owned();
            let compression = entry.compression();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            if name == "Metadata/project_settings.config" {
                let mut config: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                config["extruder_printable_height"] = serde_json::json!(["10", "325"]);
                bytes = serde_json::to_vec(&config).unwrap();
            }
            writer
                .start_file(
                    name,
                    zip::write::SimpleFileOptions::default().compression_method(compression),
                )
                .unwrap();
            writer.write_all(&bytes).unwrap();
        }
        writer.finish().unwrap();
    }
    output.into_inner()
}
