//! `Print.cpp:1587-1741` layered prime-tower clearance and the layered
//! object-object warning (`OrcaSlicer.cpp:7029,7043-7045`).
#![cfg(target_os = "linux")]

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use crate::{
    case_support::{cli_inventory as inventory, cli_run as run},
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

const CONTROL: &[u8] =
    include_bytes!("../../../../tests/parity/validation/layered-tower-clearance/tower_control.3mf");
const WRAP: &[u8] =
    include_bytes!("../../../../tests/parity/validation/layered-tower-clearance/tower_wrap.3mf");
const EXCLUDE: &[u8] =
    include_bytes!("../../../../tests/parity/validation/layered-tower-clearance/tower_exclude.3mf");
const ESTIMATED_WRAP: &[u8] = include_bytes!(
    "../../../../tests/parity/validation/layered-tower-clearance/tower_estimated_wrap.3mf"
);
const TOWER_OTHERS: &[u8] =
    include_bytes!("../../../../tests/parity/validation/layered-tower-clearance/tower_others.3mf");
const OBJECT_OTHERS: &[u8] = include_bytes!(
    "../../../../tests/parity/validation/layered-tower-clearance/object_warning.3mf"
);
const ORDER_WARNINGS: &[u8] = include_bytes!(
    "../../../../tests/parity/validation/layered-tower-clearance/order_warnings.3mf"
);

const WRAP_ERROR: &str =
    "Prime tower is too close to the clumping detection area, and collisions will be caused.";
const EXCLUDE_ERROR: &str =
    "Prime tower is too close to an exclusion area, and collisions will be caused.";
const ESTIMATED_WRAP_WARNING: &str = "Prime tower is too close to the clumping detection area. There may be collisions when printing.";
const TOWER_OTHERS_WARNING: &str =
    "Prime tower is too close to others, and collisions may be caused.";
const OBJECT_OTHERS_WARNING: &str =
    "in-recess.stl is too close to others, and collisions may be caused.";
const ORDER_WARNING: &str = "l.stl is too close to others, and collisions may be caused.";

#[test]
fn control_has_no_layered_clearance_warning_like_native() {
    let outcome = compare("tower-control", CONTROL, 0);
    assert_eq!(
        outcome.warning_blocks,
        Vec::<String>::new(),
        "{:?}",
        outcome.root
    );
}

#[test]
fn tower_wrapping_collision_is_validation_error_like_native() {
    let outcome = compare("tower-wrap", WRAP, 192);
    assert!(outcome.stderr.contains(WRAP_ERROR), "{:?}", outcome.root);
}

#[test]
fn tower_exclusion_collision_is_validation_error_like_native() {
    let outcome = compare("tower-exclude", EXCLUDE, 192);
    assert!(outcome.stderr.contains(EXCLUDE_ERROR), "{:?}", outcome.root);
}

#[test]
fn estimated_tower_wrapping_warning_matches_native() {
    let outcome = compare("tower-estimated-wrap", ESTIMATED_WRAP, 0);
    assert_warning(&outcome, ESTIMATED_WRAP_WARNING);
}

#[test]
fn tower_others_warning_matches_native() {
    let outcome = compare("tower-others", TOWER_OTHERS, 0);
    assert_warning(&outcome, TOWER_OTHERS_WARNING);
}

#[test]
fn overlapping_recess_object_warning_matches_native() {
    let outcome = compare("object-warning", OBJECT_OTHERS, 0);
    assert_warning(&outcome, OBJECT_OTHERS_WARNING);
}

#[test]
fn one_object_copy_order_warning_matches_native() {
    let outcome = compare("order-warnings", ORDER_WARNINGS, 0);
    let lines: Vec<&str> = outcome
        .warning_blocks
        .iter()
        .flat_map(|block| block.lines())
        .filter(|line| !line.is_empty())
        .collect();
    assert_eq!(
        lines,
        vec![
            format!("got warnings: {ORDER_WARNING}"),
            ORDER_WARNING.to_owned()
        ],
        "warning count differs from Native: {:?}",
        outcome.root
    );
}

fn assert_warning(outcome: &Outcome, expected: &str) {
    let line = format!("got warnings: {expected}");
    assert!(
        outcome
            .warning_blocks
            .iter()
            .any(|block| block.lines().next() == Some(line.as_str())),
        "expected {line:?} in {:?}, got {:?}",
        outcome.root,
        outcome.warning_blocks
    );
}

struct Outcome {
    root: PathBuf,
    stderr: String,
    warning_blocks: Vec<String>,
}

fn warning_blocks(log: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(log);
    let mut blocks = Vec::new();
    let mut current: Option<Vec<&str>> = None;
    for line in text.lines() {
        if line.starts_with("got warnings: ") {
            if let Some(block) = current.take() {
                blocks.push(block.join("\n"));
            }
            current = Some(vec![line]);
        } else if let Some(block) = current.as_mut() {
            if line.starts_with("update_values_to_printer_extruders_for_multiple_filaments,")
                || line.starts_with("got error")
                || line.starts_with("found slicing")
                || line.starts_with("cli mode,")
            {
                blocks.push(current.take().unwrap().join("\n"));
            } else {
                block.push(line);
            }
        }
    }
    if let Some(block) = current {
        blocks.push(block.join("\n"));
    }
    blocks
}

fn compare(name: &str, project: &[u8], expected_exit: i32) -> Outcome {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return Outcome {
            root: PathBuf::new(),
            stderr: String::new(),
            warning_blocks: Vec::new(),
        };
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-layered-tower-clearance-{name}-"))
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = root.join("input.3mf");
    fs::write(&input, project).unwrap();
    let argv: Vec<OsString> = [
        "--debug",
        "2",
        "--slice",
        "1",
        "--arrange",
        "0",
        "--outputdir",
        "out",
    ]
    .into_iter()
    .map(OsString::from)
    .chain([input.into_os_string()])
    .collect();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(
        native.status.code(),
        Some(expected_exit),
        "native exit: {root:?}\n{}",
        String::from_utf8_lossy(&native.stderr)
    );
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    let native_log = fs::read(native_cwd.join("00000.log")).unwrap();
    let ares_log = fs::read(ares_cwd.join("00000.log")).unwrap();
    let native_warnings = warning_blocks(&native_log);
    let ares_warnings = warning_blocks(&ares_log);
    assert_eq!(
        ares_warnings, native_warnings,
        "warning log differs: {root:?}"
    );
    let expected: &[&str] = if expected_exit == 0 {
        &["00000.log", "out/", "out/plate_1.gcode", "out/result.json"]
    } else {
        &["00000.log", "out/", "out/result.json"]
    };
    assert_eq!(inventory(&native_cwd), expected, "{root:?}");
    assert_eq!(inventory(&ares_cwd), expected, "{root:?}");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert!(
        result_comparison_bytes(&native_report) == result_comparison_bytes(&ares_report),
        "complete report differs: {root:?}"
    );
    let gcode_path = "out/plate_1.gcode";
    if expected_exit == 0 {
        let native_gcode = fs::read(native_cwd.join(gcode_path)).unwrap();
        let ares_gcode = fs::read(ares_cwd.join(gcode_path)).unwrap();
        compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
            .unwrap_or_else(|difference| panic!("{difference}\n{root:?}"));
    } else {
        assert!(!native_cwd.join(gcode_path).exists(), "{root:?}");
        assert!(!ares_cwd.join(gcode_path).exists(), "{root:?}");
    }
    Outcome {
        root,
        stderr: String::from_utf8_lossy(&ares.stderr).into_owned(),
        warning_blocks: ares_warnings,
    }
}
