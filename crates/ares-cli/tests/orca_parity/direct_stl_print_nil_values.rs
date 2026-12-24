//! Nullable CLI values: settings-block retention, dirty columns, NaN gates,
//! and typed refusals for non-finite emitted values (ARD-0127).

use std::{ffi::OsString, fs, io::Cursor, path::Path};

use serde_json::{Value, json};
use zip::write::SimpleFileOptions;

use super::direct_stl_print_options_support::{full_presets, run_case, stl};

const SETTINGS: &str = "Metadata/project_settings.config";

fn cube10() -> String {
    crate::runner::repo_root()
        .join("tests/parity/cube10.stl")
        .to_str()
        .unwrap()
        .to_owned()
}

fn args(actions: &[&str], input: &str) -> Vec<OsString> {
    actions
        .iter()
        .map(|arg| (*arg).to_owned())
        .chain(full_presets())
        .chain([input.to_owned()])
        .map(OsString::from)
        .collect()
}

fn run_pair(
    case: &str,
    actions: &[&str],
) -> (
    tempfile::TempDir,
    std::process::Output,
    std::process::Output,
) {
    let runner = crate::OrcaRunner::from_env().unwrap().unwrap();
    let root = tempfile::Builder::new()
        .prefix(&format!("nil-values-{case}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap();
    let argv = args(actions, &cube10());
    let native = crate::case_support::cli_run(runner.bin(), root.path(), "native", &argv);
    let ares = crate::case_support::cli_run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        root.path(),
        "ares",
        &argv,
    );
    (root, native, ares)
}

fn assert_refused(case: &str, actions: &[&str], native_exit: i32) {
    if crate::OrcaRunner::from_env().unwrap().is_none() {
        return;
    }
    let (_root, native, ares) = run_pair(case, actions);
    assert_eq!(native.status.code(), Some(native_exit), "{case}");
    assert_eq!(ares.status.code(), Some(156), "{case}");
    assert_eq!(
        String::from_utf8_lossy(&ares.stderr),
        "non-finite feedrate cannot be emitted\n",
        "{case}"
    );
}

#[test]
fn nullable_filament_vectors_keep_nil_entries_like_native() {
    for (case, option) in [
        ("retraction-length", "--filament-retraction-length=nil,1"),
        ("z-hop", "--filament-z-hop=nil,1"),
        ("retraction-speed", "--filament-retraction-speed=nil,1"),
        ("wipe-distance", "--filament-wipe-distance=nil,1"),
    ] {
        run_case(
            case,
            &[option, "--slice", "0", "--outputdir", "out"],
            &full_presets(),
            &[&stl("clean.stl")],
            0,
        );
    }
}

#[test]
fn nil_points_omit_the_dirty_column_like_native() {
    run_case(
        "extruder-offset-nil",
        &[
            "--extruder-offset=nil",
            "--slice",
            "0",
            "--outputdir",
            "out",
        ],
        &full_presets(),
        &[&stl("clean.stl")],
        0,
    );
    run_case(
        "bed-exclude-area-nil",
        &[
            "--bed-exclude-area=nil",
            "--slice",
            "0",
            "--outputdir",
            "out",
        ],
        &full_presets(),
        &[&stl("clean.stl")],
        0,
    );
}

#[test]
fn nan_acceleration_and_jerk_gates_match_native() {
    run_case(
        "default-acceleration-nil",
        &[
            "--default-acceleration=nil",
            "--slice",
            "0",
            "--outputdir",
            "out",
        ],
        &full_presets(),
        &[&stl("clean.stl")],
        0,
    );
    run_case(
        "default-jerk-nil",
        &["--default-jerk=nil", "--slice", "0", "--outputdir", "out"],
        &full_presets(),
        &[&stl("clean.stl")],
        0,
    );
}

#[test]
fn gap_infill_speed_nil_without_gap_fill_matches_native() {
    run_case(
        "gap-infill-speed-nil",
        &[
            "--gap-infill-speed=nil",
            "--slice",
            "0",
            "--outputdir",
            "out",
        ],
        &full_presets(),
        &[&stl("clean.stl")],
        0,
    );
}

#[test]
fn nan_feedrate_options_refuse_at_emission() {
    assert_refused(
        "outer-wall-speed-nil",
        &[
            "--outer-wall-speed=nil",
            "--slice",
            "0",
            "--outputdir",
            "out",
        ],
        0,
    );
    assert_refused(
        "travel-speed-z-nil",
        &["--travel-speed-z=nil", "--slice", "0", "--outputdir", "out"],
        0,
    );
    assert_refused(
        "top-solid-infill-flow-ratio-nil",
        &[
            "--top-solid-infill-flow-ratio=nil",
            "--slice",
            "0",
            "--outputdir",
            "out",
        ],
        0,
    );
}

#[test]
fn printable_area_nil_and_zero_match_native() {
    for (case, option, expected) in [
        ("printable-area-nil", "--printable-area=nil", 0),
        ("printable-area-0x0", "--printable-area=0x0", 0),
        (
            "printable-area-four-zero-points",
            "--printable-area=0x0,0x0,0x0,0x0",
            206,
        ),
    ] {
        run_case(
            case,
            &[option, "--slice", "0", "--outputdir", "out"],
            &full_presets(),
            &[&stl("clean.stl")],
            expected,
        );
    }
}

#[test]
fn bed_exclude_area_covering_bed_is_a_typed_refusal() {
    let root = tempfile::Builder::new()
        .prefix("nil-values-bed-exclude-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap();
    let argv = args(
        &[
            "--printable-area=0x0",
            "--bed-exclude-area=100x100,101x100,101x101,100x101",
            "--slice",
            "0",
            "--outputdir",
            "out",
        ],
        &cube10(),
    );
    let ares = crate::case_support::cli_run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        root.path(),
        "ares",
        &argv,
    );
    assert_eq!(ares.status.code(), Some(156));
    assert_eq!(
        String::from_utf8_lossy(&ares.stderr),
        "bed exclusion leaves no printable area\n"
    );
    let report: Value =
        serde_json::from_slice(&fs::read(root.path().join("ares/cwd/out/result.json")).unwrap())
            .unwrap();
    assert_eq!(
        report["error_string"],
        "bed exclusion leaves no printable area"
    );
    assert_eq!(report["return_code"], -100);
}

#[test]
fn extruder_max_nozzle_count_nil_reports_native_bad_alloc() {
    let root = tempfile::Builder::new()
        .prefix("nil-values-max-nozzle-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap();
    let argv = args(
        &[
            "--extruder-max-nozzle-count=nil",
            "--slice",
            "0",
            "--outputdir",
            "out",
        ],
        &cube10(),
    );
    let ares = crate::case_support::cli_run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        root.path(),
        "ares",
        &argv,
    );
    assert_eq!(ares.status.code(), Some(156));
    assert_eq!(String::from_utf8_lossy(&ares.stderr), "std::bad_alloc\n");
    let report: Value =
        serde_json::from_slice(&fs::read(root.path().join("ares/cwd/out/result.json")).unwrap())
            .unwrap();
    assert_eq!(
        report["error_string"],
        "Failed slicing the model. Please verify the slicing of all plates on Orca Slicer before uploading."
    );
    assert_eq!(report["return_code"], -100);
    assert_eq!(
        fs::read_dir(root.path().join("ares/cwd/out"))
            .unwrap()
            .count(),
        1
    );
}

fn project_with_gap_speed_nil() -> Vec<u8> {
    let base =
        include_bytes!("../../../../tests/parity/standalone-thin-gap-fill/frame-and-block.3mf");
    let mut input = zip::ZipArchive::new(Cursor::new(base)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let entry = input.by_index(index).unwrap();
        if entry.name() != SETTINGS {
            output.raw_copy_file(entry).unwrap();
            continue;
        }
        let mut settings: Value = serde_json::from_reader(entry).unwrap();
        settings["gap_infill_speed"] = json!(["nil"]);
        output
            .start_file(SETTINGS, SimpleFileOptions::DEFAULT)
            .unwrap();
        serde_json::to_writer(&mut output, &settings).unwrap();
    }
    output.finish().unwrap().into_inner()
}

#[test]
fn printable_area_nil_and_zero_match_native_on_3mf() {
    let Some(runner) = crate::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = include_bytes!("../../../../tests/parity/interface-shells/two-region-prism.3mf");
    for (case, option) in [
        ("printable-area-nil-3mf", "--printable-area=nil"),
        ("printable-area-0x0-3mf", "--printable-area=0x0"),
    ] {
        let root = tempfile::Builder::new()
            .prefix(&format!("nil-values-{case}-"))
            .tempdir_in(crate::artifacts::root_from_env().unwrap())
            .unwrap();
        let input = root.path().join("prism.3mf");
        fs::write(&input, project).unwrap();
        let argv: Vec<OsString> = ["--slice", "0", "--outputdir", "out", option]
            .into_iter()
            .map(OsString::from)
            .chain(full_presets().into_iter().map(OsString::from))
            .chain([input.into_os_string()])
            .collect();
        let native = crate::case_support::cli_run(runner.bin(), root.path(), "native", &argv);
        let ares = crate::case_support::cli_run(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            root.path(),
            "ares",
            &argv,
        );
        assert_eq!(native.status.code(), Some(206), "{case}");
        assert_eq!(ares.status.code(), Some(206), "{case}");
        assert_eq!(ares.stdout, native.stdout, "{case}");
        assert_eq!(ares.stderr, native.stderr, "{case}");
        let native_result = root.path().join("native/cwd/out/result.json");
        let ares_result = root.path().join("ares/cwd/out/result.json");
        assert_eq!(ares_result.exists(), native_result.exists(), "{case}");
        if native_result.exists() {
            assert_eq!(
                crate::native_wall_clock::result_comparison_bytes(&fs::read(&ares_result).unwrap()),
                crate::native_wall_clock::result_comparison_bytes(
                    &fs::read(&native_result).unwrap()
                ),
                "{case}"
            );
        }
    }
}

#[test]
fn gap_infill_speed_nil_on_gap_fill_fixture_matches_native() {
    let Some(runner) = crate::OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("nil-values-gap-fill-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap();
    let input = root.path().join("gap.3mf");
    fs::write(&input, project_with_gap_speed_nil()).unwrap();
    let argv: Vec<OsString> = ["--debug", "0", "--slice", "0", "--outputdir", "out"]
        .into_iter()
        .map(OsString::from)
        .chain([input.into_os_string()])
        .collect();
    let native = crate::case_support::cli_run(runner.bin(), root.path(), "native", &argv);
    let ares = crate::case_support::cli_run(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        root.path(),
        "ares",
        &argv,
    );
    assert_eq!(native.status.code(), Some(0));
    assert_eq!(ares.status.code(), Some(0));
    let native = fs::read(root.path().join("native/cwd/out/plate_1.gcode")).unwrap();
    let ares = fs::read(root.path().join("ares/cwd/out/plate_1.gcode")).unwrap();
    let strip = |bytes: &[u8]| {
        bytes
            .split_inclusive(|byte| *byte == b'\n')
            .filter(|line| !line.starts_with(b"; generated by "))
            .flatten()
            .copied()
            .collect::<Vec<_>>()
    };
    assert!(strip(&ares) == strip(&native));
}
