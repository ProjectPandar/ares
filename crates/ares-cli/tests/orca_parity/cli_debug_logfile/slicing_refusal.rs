use std::{fs, path::Path};

use serde_json::Value;

use super::saved_template::artifact_dir;
use crate::{
    case_support::{cli_no_check::inventory, invoke_cli},
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const PLAIN: &[u8] = b"found slicing or export error for partplate 1\n";
const FIRST: &[u8] = b"found slicing or export error for partplate 1: cut-prism.stl: One object has an empty first layer and can't be printed. Please Cut the bottom or enable supports.\n";
const TWO: &[u8] = b"found slicing or export error for partplate 1: cut-prism.stl: One object has an empty first layer and can't be printed. Please Cut the bottom or enable supports.\ncut-prism.stl: One object has an empty first layer and can't be printed. Please Cut the bottom or enable supports.\n";
const NOZZLE: &[u8] = b"6833, can not find filament_volume_map/filament_nozzle_map/filament_map under Nozzle Manual mode\n";
const U1_PREFIX: &[u8] = b"get_extruder_variant_string, unsupported NozzleVolumeType=21840\n";

struct Refusal {
    source: &'static str,
    args: &'static [&'static str],
    exit: i32,
    log: Option<&'static str>,
    expected: &'static [u8],
    native_prefix: &'static [u8],
    qhull_stderr: bool,
}

const MISSING_LAYERS: Refusal = Refusal {
    source: "arrange-hull/duplicate-original.3mf",
    args: &["--slice", "1", "--outputdir", "out"],
    exit: 156,
    log: Some("00000.log"),
    expected: PLAIN,
    native_prefix: b"",
    qhull_stderr: true,
};

const GROUPING: Refusal = Refusal {
    source: "master-extruder-id/stock-right-only.3mf",
    args: &["--slice", "1", "--outputdir", "out"],
    exit: 156,
    log: Some("00000.log"),
    expected: PLAIN,
    native_prefix: b"",
    qhull_stderr: false,
};

const EMPTY_FIRST_LAYER: Refusal = Refusal {
    source: "planar-cut/drop-lifted.3mf",
    args: &["--slice", "1", "--outputdir", "out"],
    exit: 156,
    log: Some("00000.log"),
    expected: FIRST,
    native_prefix: U1_PREFIX,
    qhull_stderr: false,
};

const TWO_EMPTY_FIRST_LAYERS: Refusal = Refusal {
    source: "planar-cut/printable-auto-drop-floating-two.3mf",
    args: &["--slice", "1", "--outputdir", "out"],
    exit: 156,
    log: Some("00000.log"),
    expected: TWO,
    native_prefix: U1_PREFIX,
    qhull_stderr: false,
};

const TOWER: Refusal = Refusal {
    source: "type1-generated-footprint/explicit-west-low.3mf",
    args: &["--slice", "1", "--outputdir", "out"],
    exit: 156,
    log: Some("00000.log"),
    expected: PLAIN,
    native_prefix: b"",
    qhull_stderr: false,
};

const TOWER_FOOTPRINT_LOG: &[u8] = b"wipe tower footprint [10.1519,215.067]-[51.5049,256.42] leaves printable [0,0]-[256,256]\nfound slicing or export error for partplate 1\n";

const TOWER_FOOTPRINT: Refusal = Refusal {
    source: "type1-generated-footprint/fillet-off.3mf",
    args: &["--slice", "1", "--outputdir", "out"],
    exit: 156,
    log: Some("00000.log"),
    expected: TOWER_FOOTPRINT_LOG,
    native_prefix: b"",
    qhull_stderr: false,
};

const NOZZLE_MISSING_MAPS: Refusal = Refusal {
    source: "bbl-type1-tower/h2c-0.8-same-head.3mf",
    args: &["--slice", "1", "--outputdir", "out"],
    exit: 254,
    log: Some("00000.log"),
    expected: NOZZLE,
    native_prefix: b"",
    qhull_stderr: false,
};

#[test]
fn selected_plate_logs_missing_layers() {
    verify(MISSING_LAYERS);
}

#[test]
fn all_plates_log_missing_layers() {
    verify(Refusal {
        args: &["--slice", "0", "--outputdir", "out"],
        ..MISSING_LAYERS
    });
}

#[test]
fn sliced_export_logs_missing_layers() {
    verify(Refusal {
        args: &["--slice", "1", "--export-3mf", "out.3mf"],
        ..MISSING_LAYERS
    });
}

#[test]
fn selected_plate_logs_grouping_failure() {
    verify(GROUPING);
}

#[test]
fn selected_plate_logs_empty_first_layer() {
    verify(EMPTY_FIRST_LAYER);
}

#[test]
fn all_plates_log_empty_first_layer() {
    verify(Refusal {
        args: &["--slice", "0", "--outputdir", "out"],
        ..EMPTY_FIRST_LAYER
    });
}

#[test]
fn selected_plate_logs_two_empty_first_layers() {
    verify(TWO_EMPTY_FIRST_LAYERS);
}

#[test]
fn selected_plate_logs_tower_clearance() {
    verify(TOWER);
}

#[test]
fn selected_plate_logs_tower_footprint() {
    verify(TOWER_FOOTPRINT);
}

#[test]
fn all_plates_logs_tower_footprint() {
    verify(Refusal {
        args: &["--slice", "0", "--outputdir", "out"],
        ..TOWER_FOOTPRINT
    });
}

#[test]
fn sliced_export_logs_tower_footprint() {
    verify(Refusal {
        args: &["--slice", "1", "--export-3mf", "out.3mf"],
        ..TOWER_FOOTPRINT
    });
}

#[test]
fn debug_zero_suppresses_slicing_record() {
    verify(Refusal {
        args: &["--debug", "0", "--slice", "1", "--outputdir", "out"],
        log: None,
        expected: b"",
        ..MISSING_LAYERS
    });
}

#[test]
fn logfile_redirects_slicing_record() {
    verify(Refusal {
        args: &[
            "--logfile",
            "diag.log",
            "--slice",
            "1",
            "--outputdir",
            "out",
        ],
        log: Some("diag.log"),
        ..MISSING_LAYERS
    });
}

#[test]
fn selected_plate_logs_nozzle_manual_missing_maps() {
    verify(NOZZLE_MISSING_MAPS);
}

#[test]
fn selected_plate_logs_nozzle_manual_partial_maps() {
    verify(Refusal {
        args: &[
            "--slice",
            "1",
            "--outputdir",
            "out",
            "--filament-map",
            "2,2",
            "--filament-nozzle-map",
            "1,2",
        ],
        ..NOZZLE_MISSING_MAPS
    });
}

#[test]
fn logfile_redirects_nozzle_manual_record() {
    verify(Refusal {
        args: &[
            "--logfile",
            "diag.log",
            "--slice",
            "1",
            "--outputdir",
            "out",
        ],
        log: Some("diag.log"),
        ..NOZZLE_MISSING_MAPS
    });
}

#[test]
fn debug_zero_suppresses_nozzle_manual_record() {
    verify(Refusal {
        args: &["--debug", "0", "--slice", "1", "--outputdir", "out"],
        log: None,
        expected: b"",
        ..NOZZLE_MISSING_MAPS
    });
}

#[test]
fn all_plates_nozzle_manual_success_creates_no_record() {
    verify(Refusal {
        args: &["--slice", "0", "--outputdir", "out"],
        exit: 0,
        log: None,
        expected: b"",
        ..NOZZLE_MISSING_MAPS
    });
}

fn verify(case: Refusal) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir("slicing-refusal-");
    let source_cwd = root.join("source/cwd");
    fs::create_dir_all(&source_cwd).unwrap();
    let source = repo_root().join("tests/parity").join(case.source);
    assert_eq!(
        invoke_cli(
            runner.bin(),
            &source_cwd,
            &["--export-3mf", "saved.3mf", source.to_str().unwrap()]
        ),
        Some(0),
        "{root:?}"
    );
    let saved = fs::read(source_cwd.join("saved.3mf")).unwrap();
    let mut argv = case.args.to_vec();
    argv.push("saved.3mf");

    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    for (cwd, bin) in [
        (&native_cwd, runner.bin().as_path()),
        (&ares_cwd, Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        fs::create_dir_all(cwd).unwrap();
        if case.args.contains(&"--outputdir") {
            fs::create_dir(cwd.join("out")).unwrap();
        }
        fs::write(cwd.join("saved.3mf"), &saved).unwrap();
        assert_eq!(invoke_cli(bin, cwd, &argv), Some(case.exit), "{cwd:?}");
        assert_eq!(fs::read(cwd.join("saved.3mf")).unwrap(), saved);
    }

    assert_eq!(
        fs::read(root.join("native/stdout.log")).unwrap(),
        fs::read(root.join("ares/stdout.log")).unwrap(),
        "{root:?}"
    );
    let native_stderr = fs::read(root.join("native/stderr.log")).unwrap();
    let ares_stderr = fs::read(root.join("ares/stderr.log")).unwrap();
    if case.qhull_stderr {
        compare_qhull_stderr(&native_stderr, &ares_stderr, &root);
    } else {
        assert_eq!(ares_stderr, native_stderr, "{root:?}");
    }

    let result = if case.args.contains(&"--outputdir") {
        "out/result.json"
    } else {
        "result.json"
    };
    let native_result = fs::read(native_cwd.join(result)).unwrap();
    let ares_result = fs::read(ares_cwd.join(result)).unwrap();
    let report: Value = serde_json::from_slice(&native_result).unwrap();
    let expected_plate = if case.exit == 0 { 0 } else { 1 };
    assert_eq!(report["plate_index"], expected_plate, "{root:?}");
    assert_eq!(
        result_comparison_bytes(&ares_result),
        result_comparison_bytes(&native_result),
        "{root:?}"
    );

    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    match case.log {
        Some(path) => {
            let native_log = fs::read(native_cwd.join(path)).unwrap();
            let ares_log = fs::read(ares_cwd.join(path)).unwrap();
            let mut expected_native = case.native_prefix.to_vec();
            expected_native.extend_from_slice(case.expected);
            assert_eq!(native_log, expected_native, "Native log: {root:?}");
            assert_eq!(ares_log, case.expected, "Ares log: {root:?}");
        }
        None => {
            assert!(!native_cwd.join("00000.log").exists(), "{root:?}");
            assert!(!ares_cwd.join("00000.log").exists(), "{root:?}");
        }
    }
}

fn compare_qhull_stderr(native: &[u8], ares: &[u8], root: &Path) {
    let hull = native.strip_suffix(ares).expect("stderr differs");
    let hull = std::str::from_utf8(hull).unwrap();
    assert_eq!(hull.matches("Qhull messages at ~Qhull()").count(), 2);
    assert!(hull.starts_with("\nQhull messages at ~Qhull()\nQH7089"));
    let (first, second) = hull.split_at(hull.len() / 2);
    assert_eq!(first, second, "{root:?}");
}
