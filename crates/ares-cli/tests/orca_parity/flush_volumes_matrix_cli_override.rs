//! Short CLI `--flush-volumes-matrix` overrides across matrix rebuild and footer scaling.
#![cfg(target_os = "linux")]

use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{
    case_support::{cli_inventory, invoke_cli},
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

const H2D: &[u8] = include_bytes!(
    "../../../../tests/parity/flush-volumes-matrix-cli/h2d-single-pla-high-flow.3mf"
);
const K1: &[u8] =
    include_bytes!("../../../../tests/parity/flush-volumes-matrix-cli/k1-single-pla.3mf");
const K1_HEAD1: &[u8] = include_bytes!(
    "../../../../tests/parity/flush-volumes-matrix-cli/k1-single-pla-head1-only.3mf"
);
const X2D: &[u8] = include_bytes!(
    "../../../../tests/parity/filament-group-flush-geometry/x2d_pla_auto_map_first_head_area_excludes_left_object.3mf"
);
const CORE_ONE: &[u8] =
    include_bytes!("../../../../tests/parity/flush-volumes-matrix-cli/core-one-single-pla.3mf");
const MATRIX_ERROR: &str = "Flush volumes matrix do not match to the correct size!";

fn artifact_dir() -> PathBuf {
    tempfile::Builder::new()
        .prefix("flush-volumes-matrix-cli-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn compare_row(label: &str, input: &[u8], flags: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir();
    let mut argv = vec!["--slice", "1", "--outputdir", "out"];
    argv.extend_from_slice(flags);
    argv.push("input.3mf");
    let mut codes = [None, None];
    for (index, (engine, bin)) in [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ]
    .into_iter()
    .enumerate()
    {
        let cwd = root.join(engine).join("cwd");
        fs::create_dir_all(&cwd).unwrap();
        fs::write(cwd.join("input.3mf"), input).unwrap();
        codes[index] = invoke_cli(bin, &cwd, &argv);
    }
    let native = root.join("native");
    let ares = root.join("ares");
    let native_cwd = native.join("cwd");
    let ares_cwd = ares.join("cwd");
    let context = format!("{label}; {root:?}");
    assert_eq!(codes[1], codes[0], "exit code mismatch: {context}");
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(ares.join(channel)).unwrap(),
            fs::read(native.join(channel)).unwrap(),
            "{channel} mismatch: {context}"
        );
    }
    assert_eq!(
        cli_inventory(&ares_cwd),
        cli_inventory(&native_cwd),
        "inventory mismatch: {context}"
    );
    assert_eq!(
        fs::read(ares_cwd.join("00000.log")).ok(),
        fs::read(native_cwd.join("00000.log")).ok(),
        "00000.log mismatch: {context}"
    );
    let native_report = fs::read(native_cwd.join("out/result.json")).ok();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).ok();
    match (native_report, ares_report) {
        (Some(native_report), Some(ares_report)) => assert_eq!(
            result_comparison_bytes(&ares_report),
            result_comparison_bytes(&native_report),
            "result.json mismatch: {context}"
        ),
        (None, None) => {}
        _ => panic!("result.json presence mismatch: {context}"),
    }
    let native_gcode = fs::read(native_cwd.join("out/plate_1.gcode")).ok();
    let ares_gcode = fs::read(ares_cwd.join("out/plate_1.gcode")).ok();
    match (native_gcode, ares_gcode) {
        (Some(native_gcode), Some(ares_gcode)) => {
            compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
                .unwrap_or_else(|error| panic!("gcode mismatch: {context}: {error}"));
        }
        (None, None) => {}
        _ => panic!("gcode presence mismatch: {context}"),
    }
}

#[test]
fn short_flush_volumes_matrix_rebuild_is_rejected_with_typed_error() {
    let root = artifact_dir();
    let cwd = root.join("ares/cwd");
    fs::create_dir_all(cwd.join("out")).unwrap();
    fs::write(cwd.join("input.3mf"), H2D).unwrap();
    let code = invoke_cli(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &cwd,
        &[
            "--slice",
            "1",
            "--outputdir",
            "out",
            "--flush-volumes-matrix",
            "0.5",
            "input.3mf",
        ],
    );
    let context = format!("short-matrix; {root:?}");
    assert_eq!(code, Some(156), "{context}");
    assert_eq!(
        String::from_utf8_lossy(&fs::read(root.join("ares/stdout.log")).unwrap()),
        "run found error, return -100, exit...\n",
        "{context}"
    );
    assert_eq!(
        String::from_utf8_lossy(&fs::read(root.join("ares/stderr.log")).unwrap()),
        format!("{MATRIX_ERROR}\n"),
        "{context}"
    );
    assert!(!cwd.join("out/plate_1.gcode").exists(), "{context}");
    let report = fs::read_to_string(cwd.join("out/result.json")).unwrap();
    assert!(report.contains("\"return_code\": -100"), "{context}");
    assert!(report.contains("\"plate_index\": 1"), "{context}");
}

#[test]
fn h2d_flush_volumes_matrix_cli_two_entries_match_native() {
    compare_row("h2d-two", H2D, &["--flush-volumes-matrix", "0.5,0.6"]);
}

#[test]
fn h2d_flush_volumes_matrix_cli_three_entries_match_native() {
    compare_row("h2d-three", H2D, &["--flush-volumes-matrix", "0.5,0.6,0.7"]);
}

#[test]
fn h2d_flush_volumes_matrix_cli_four_entries_match_native() {
    compare_row(
        "h2d-four",
        H2D,
        &["--flush-volumes-matrix", "0.5,0.6,0.7,0.8"],
    );
}

#[test]
fn k1_nozzle_diameter_override_preserves_saved_flush_matrix() {
    compare_row("k1-two-nozzles", K1, &["--nozzle-diameter", "0.4,0.4"]);
}

#[test]
fn h2d_nozzle_diameter_fewer_nozzles_matches_native_refusal() {
    compare_row("h2d-fewer-nozzles", H2D, &["--nozzle-diameter", "0.4"]);
}

#[test]
fn k1_two_nozzles_with_nozzle_volume_type_matches_native() {
    compare_row(
        "k1-two-nozzles-volume-type",
        K1,
        &[
            "--nozzle-diameter",
            "0.4,0.4",
            "--nozzle-volume-type",
            "Standard,Standard",
        ],
    );
}

#[test]
fn k1_head1_only_manual_map_with_nozzle_override_matches_native() {
    compare_row(
        "k1-head1-manual-map",
        K1_HEAD1,
        &[
            "--nozzle-diameter",
            "0.4,0.4",
            "--filament-map-mode",
            "Manual",
            "--filament-map",
            "2",
        ],
    );
}

#[test]
fn x2d_fewer_nozzles_manual_map_refusal_matches_native() {
    compare_row(
        "x2d-manual-fewer",
        X2D,
        &[
            "--debug",
            "0",
            "--nozzle-diameter",
            "0.4",
            "--filament-map-mode",
            "Manual",
            "--filament-map",
            "1,1,1",
        ],
    );
}

#[test]
fn k1_flush_volumes_matrix_cli_one_entry_matches_native() {
    compare_row("k1-one", K1, &["--flush-volumes-matrix", "0.5"]);
}

#[test]
fn k1_flush_volumes_matrix_cli_two_entries_match_native() {
    compare_row("k1-two", K1, &["--flush-volumes-matrix", "0.5,0.6"]);
}

#[test]
fn k1_flush_volumes_matrix_cli_three_entries_match_native() {
    compare_row("k1-three", K1, &["--flush-volumes-matrix", "0.5,0.6,0.7"]);
}

#[test]
fn k1_flush_volumes_matrix_cli_four_entries_match_native() {
    compare_row(
        "k1-four",
        K1,
        &["--flush-volumes-matrix", "0.5,0.6,0.7,0.8"],
    );
}

#[test]
fn core_one_flush_volumes_matrix_cli_one_entry_matches_native() {
    compare_row("core-one-one", CORE_ONE, &["--flush-volumes-matrix", "0.5"]);
}

#[test]
fn core_one_flush_volumes_matrix_cli_two_entries_match_native() {
    compare_row(
        "core-one-two",
        CORE_ONE,
        &["--flush-volumes-matrix", "0.5,0.6"],
    );
}

#[test]
fn core_one_flush_volumes_matrix_cli_three_entries_match_native() {
    compare_row(
        "core-one-three",
        CORE_ONE,
        &["--flush-volumes-matrix", "0.5,0.6,0.7"],
    );
}

#[test]
fn core_one_flush_volumes_matrix_cli_four_entries_match_native() {
    compare_row(
        "core-one-four",
        CORE_ONE,
        &["--flush-volumes-matrix", "0.5,0.6,0.7,0.8"],
    );
}
