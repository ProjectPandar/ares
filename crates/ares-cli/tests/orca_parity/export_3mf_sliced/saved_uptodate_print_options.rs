use std::{fs, path::Path};

use super::invoke;
use crate::{
    OrcaRunner, load_settings_cli::banner_normalized, native_wall_clock::result_comparison_bytes,
    runner::repo_root,
};

const MK4: &str = "tests/parity/adaptive-cubic-bodies/mk4-stock.3mf";
const X1C: &str = "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf";
const TWO_PLATES: &str = "tests/parity/custom-gcode-overview/two-plates.3mf";

#[test]
fn saved_mk4_uptodate_printer_settings_id_matches_native() {
    compare_case(
        MK4,
        "1",
        &["--uptodate", "--printer-settings-id", "census"],
        1,
        &["; printer_settings_id = census"],
    );
}

#[test]
fn saved_mk4_uptodate_wall_loops_matches_native() {
    compare_case(
        MK4,
        "1",
        &["--uptodate", "--wall-loops", "2"],
        1,
        &["; wall_loops = 2"],
    );
}

#[test]
fn saved_mk4_uptodate_ironing_angle_matches_native() {
    compare_case(
        MK4,
        "1",
        &["--uptodate", "--ironing-angle", "30"],
        1,
        &["; ironing_angle = 30"],
    );
}

#[test]
fn saved_x1c_uptodate_printer_settings_id_matches_native() {
    compare_case(
        X1C,
        "1",
        &["--uptodate", "--printer-settings-id", "census"],
        1,
        &["; printer_settings_id = census"],
    );
}

#[test]
fn saved_mk4_uptodate_control_matches_native() {
    compare_case(
        MK4,
        "1",
        &["--uptodate"],
        1,
        &[
            "; printer_settings_id = Prusa MK4 0.4 nozzle",
            "; wall_loops = 3",
        ],
    );
}

#[test]
fn saved_mk4_without_uptodate_override_control_matches_native() {
    compare_case(MK4, "1", &["--wall-loops", "2"], 1, &["; wall_loops = 2"]);
}

#[test]
fn saved_mk4_uptodate_slice_zero_matches_native() {
    compare_case(
        MK4,
        "0",
        &["--uptodate", "--wall-loops", "2"],
        1,
        &["; wall_loops = 2"],
    );
}

#[test]
fn saved_two_plates_uptodate_plate_two_matches_native() {
    compare_case(
        TWO_PLATES,
        "2",
        &["--uptodate", "--wall-loops", "2"],
        2,
        &["; wall_loops = 2"],
    );
}

fn compare_case(
    fixture: &str,
    selector: &str,
    flags: &[&str],
    plate: u32,
    expected_footer: &[&str],
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = root.join("source/cwd");
    fs::create_dir_all(&source).unwrap();
    fs::copy(repo_root().join(fixture), source.join("input.3mf")).unwrap();
    assert_eq!(
        invoke(
            runner.bin(),
            &source,
            &["--debug", "0", "--export-3mf", "saved.3mf", "input.3mf"],
        ),
        Some(0),
        "Native resave at {source:?}"
    );
    let saved = fs::read(source.join("saved.3mf")).unwrap();

    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for cwd in [&native, &ares] {
        fs::create_dir_all(cwd.join("out")).unwrap();
        fs::write(cwd.join("saved.3mf"), &saved).unwrap();
    }
    let argv = [
        &["--debug", "0", "--slice", selector, "--outputdir", "out"][..],
        flags,
        &["saved.3mf"],
    ]
    .concat();
    assert_eq!(
        invoke(runner.bin(), &native, &argv),
        Some(0),
        "Native slice at {native:?}"
    );
    assert_eq!(
        invoke(Path::new(env!("CARGO_BIN_EXE_ares")), &ares, &argv),
        Some(0),
        "Ares slice at {ares:?}"
    );

    for name in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(root.join("native").join(name)).unwrap(),
            fs::read(root.join("ares").join(name)).unwrap(),
            "{name} at {root:?}"
        );
    }
    let report = native.join("out/result.json");
    let ares_report = ares.join("out/result.json");
    assert_eq!(
        result_comparison_bytes(&fs::read(&report).unwrap()),
        result_comparison_bytes(&fs::read(&ares_report).unwrap()),
        "result.json at {root:?}"
    );
    let gcode_name = format!("out/plate_{plate}.gcode");
    let native_gcode = banner_normalized(&fs::read(native.join(&gcode_name)).unwrap());
    let ares_gcode = banner_normalized(&fs::read(ares.join(&gcode_name)).unwrap());
    assert_eq!(native_gcode, ares_gcode, "G-code at {root:?}");
    let text = std::str::from_utf8(&native_gcode).unwrap();
    for line in expected_footer {
        assert!(
            text.lines().any(|actual| actual == *line),
            "missing {line:?} at {root:?}"
        );
    }
}
