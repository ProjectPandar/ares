//! H2D single-filament right-nozzle `extruder_printable_area` parity rows.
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

const H2D_RIGHT: &[u8] =
    include_bytes!("../../../../tests/parity/brim-extruder-printable/single-pla-right.3mf");
const LEFT_AREA: &str = "0x0,325x0,325x320,0x320";
const RIGHT_AREA: &str = "25x0,350x0,350x320,25x320";
const SINGLE_AREA: &str = "0x0,384x0,384x384,0x384";

fn artifact_dir() -> PathBuf {
    tempfile::Builder::new()
        .prefix("brim-extruder-printable-")
        .tempdir_in(crate::artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn compare_row(label: &str, flags: &[&str]) {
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
        fs::write(cwd.join("input.3mf"), H2D_RIGHT).unwrap();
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
fn brim_extruder_printable_single_entry_matches_native() {
    compare_row("single-entry", &["--extruder-printable-area", SINGLE_AREA]);
}

#[test]
fn brim_extruder_printable_saved_area_matches_native() {
    compare_row("saved-area", &[]);
}

#[test]
fn brim_extruder_printable_two_entry_override_matches_native() {
    let area = format!("{LEFT_AREA}#{RIGHT_AREA}");
    compare_row("two-entry", &["--extruder-printable-area", &area]);
}

#[test]
fn brim_extruder_printable_scalar_nozzle_diameter_grouping_error_matches_native() {
    compare_row("scalar-nozzle-diameter", &["--nozzle-diameter", "0.6"]);
}
