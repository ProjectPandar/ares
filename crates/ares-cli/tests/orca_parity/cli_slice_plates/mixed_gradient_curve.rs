use std::{ffi::OsString, fs, path::Path};

use super::super::cli_no_check::{inventory, run};
use super::{compare, outputs};
use crate::runner::{OrcaRunner, repo_root};

const MK4: &str = "tests/parity/adaptive-cubic-bodies/mk4-stock.3mf";
const X1C: &str = "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf";

#[test]
fn two_slot_curve_override_keeps_slots_on_x1c() {
    verify(X1C, "0,0;1,1", "0,0;1,1");
}

#[test]
fn two_slot_curve_override_keeps_slots_on_mk4() {
    verify(MK4, "0,0;1,1", "0,0;1,1");
}

#[test]
fn three_slot_curve_override_keeps_slots_on_x1c() {
    verify(X1C, "0,0;1,1;2,2", "0,0;1,1;2,2");
}

#[test]
fn whitespace_curve_override_trims_inter_slot_space() {
    verify(X1C, "0,0; 1,1", "0,0;1,1");
}

#[test]
fn single_slot_curve_override_control_stays_equal() {
    verify(X1C, "1", "1");
}

fn verify(model: &str, curve: &str, expected: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("mixed-gradient-curve-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let input = fs::canonicalize(repo_root().join(model)).unwrap();
    let mut argv: Vec<OsString> = [
        "--slice",
        "1",
        "--outputdir",
        "out",
        "--filament-mixed-gradient-curve",
        curve,
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    argv.push(input.into_os_string());
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(
        inventory(&native_cwd),
        ["out/", "out/plate_1.gcode", "out/result.json"],
        "{root:?}"
    );
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    assert_eq!(footer(&native_cwd), expected, "{root:?}");
    assert_eq!(footer(&ares_cwd), expected, "{root:?}");
    compare(
        &outputs(&native_cwd, true, &["plate_1.gcode"]),
        &outputs(&ares_cwd, true, &["plate_1.gcode"]),
        false,
        &root,
    );
}

fn footer(cwd: &Path) -> String {
    let gcode = fs::read_to_string(cwd.join("out/plate_1.gcode")).unwrap();
    gcode
        .lines()
        .find_map(|line| line.strip_prefix("; filament_mixed_gradient_curve = "))
        .expect("config footer line")
        .to_owned()
}
