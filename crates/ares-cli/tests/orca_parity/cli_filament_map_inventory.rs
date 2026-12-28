use std::{fs, path::Path, process::Command};

use super::direct_stl_slice::{inventory, normalized_report};
use crate::OrcaRunner;

const MANUAL: &[u8] =
    include_bytes!("../../../../tests/parity/h2c-manual-hybrid/mixed-high-flow.3mf");
const HYBRID: &[u8] =
    include_bytes!("../../../../tests/parity/h2c-auto-flush-hybrid/right-3-3.3mf");
const MIXED_STANDARD: &[u8] =
    include_bytes!("../../../../tests/parity/h2c-manual-hybrid/mixed-standard.3mf");
const MAX_ONE: [&str; 2] = ["--extruder-max-nozzle-count", "1,1"];

const DETAILED_FLUSH: [&str; 5] = [
    "; filament_map_mode = Auto For Flush",
    "; filament_map = 2",
    "; filament_map_2 = 1",
    "; filament_nozzle_map = 1",
    "; filament_volume_map = 2",
];

const DETAILED_MATCH: [&str; 5] = [
    "; filament_map_mode = Auto For Match",
    "; filament_map = 2",
    "; filament_map_2 = 1",
    "; filament_nozzle_map = 1",
    "; filament_volume_map = 2",
];

#[test]
fn no_rack_detailed_auto_for_flush_selector_zero_matches_native() {
    compare_map_lines_and_report(MANUAL, "0", "Auto For Flush", &MAX_ONE, &DETAILED_FLUSH);
}

#[test]
fn no_rack_detailed_auto_for_flush_selector_one_matches_native() {
    compare_map_lines_and_report(MANUAL, "1", "Auto For Flush", &MAX_ONE, &DETAILED_FLUSH);
}

#[test]
fn no_rack_detailed_auto_for_match_selector_zero_matches_native() {
    compare_map_lines_and_report(MANUAL, "0", "Auto For Match", &MAX_ONE, &DETAILED_MATCH);
}

#[test]
fn no_rack_detailed_auto_for_match_selector_one_matches_native() {
    compare_map_lines_and_report(MANUAL, "1", "Auto For Match", &MAX_ONE, &DETAILED_MATCH);
}

#[test]
fn no_rack_detailed_hybrid_auto_for_flush_matches_native() {
    compare_map_lines_and_report(HYBRID, "1", "Auto For Flush", &MAX_ONE, &DETAILED_FLUSH);
}

#[test]
fn no_rack_detailed_hybrid_auto_for_match_matches_native() {
    compare_map_lines_and_report(HYBRID, "1", "Auto For Match", &MAX_ONE, &DETAILED_MATCH);
}

#[test]
fn no_rack_detailed_mixed_standard_auto_for_flush_matches_native() {
    compare_map_lines_and_report(
        MIXED_STANDARD,
        "1",
        "Auto For Flush",
        &MAX_ONE,
        &DETAILED_FLUSH,
    );
}

#[test]
fn no_rack_detailed_mixed_standard_auto_for_match_matches_native() {
    compare_map_lines_and_report(
        MIXED_STANDARD,
        "1",
        "Auto For Match",
        &MAX_ONE,
        &DETAILED_MATCH,
    );
}

#[test]
fn no_rack_detailed_manual_control_matches_native() {
    compare_map_lines_and_report(
        MANUAL,
        "0",
        "Manual",
        &MAX_ONE,
        &[
            "; filament_map_mode = Manual",
            "; filament_map = 2",
            "; filament_map_2 = 1",
            "; filament_nozzle_map = 1",
            "; filament_volume_map = 2",
        ],
    );
}

#[test]
fn rack_auto_for_flush_control_matches_native() {
    compare_map_lines_and_report(
        MANUAL,
        "1",
        "Auto For Flush",
        &[],
        &[
            "; filament_map_mode = Auto For Flush",
            "; filament_map = 2",
            "; filament_map_2 = 1",
            "; filament_nozzle_map = 1",
            "; filament_volume_map = 0",
        ],
    );
}

fn compare_map_lines_and_report(
    project: &[u8],
    plate: &str,
    mode: &str,
    flags: &[&str],
    expected: &[&str],
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    fs::write(root.join("input.3mf"), project).unwrap();
    let output_plate = if plate == "0" { "1" } else { plate };
    let args = [
        "--slice",
        plate,
        "--filament-map-mode",
        mode,
        "--outputdir",
        "out",
    ];
    let run = |producer: &str, bin: &Path| {
        let dir = root.join(producer);
        let out = dir.join("out");
        fs::create_dir_all(&out).unwrap();
        let output = crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(&dir)
                .args(args)
                .args(flags)
                .arg(root.join("input.3mf")),
        );
        fs::write(dir.join("stdout"), &output.stdout).unwrap();
        fs::write(dir.join("stderr"), &output.stderr).unwrap();
        fs::write(dir.join("exit"), output.status.code().unwrap().to_string()).unwrap();
        assert_eq!(output.status.code(), Some(0), "{dir:?}");
        let report = normalized_report(&out);
        assert_eq!(report["return_code"], 0, "{dir:?}");
        assert_eq!(
            report["plate_index"],
            plate.parse::<u32>().unwrap(),
            "{dir:?}"
        );
        assert_eq!(
            inventory(&out),
            vec![
                format!("plate_{output_plate}.gcode"),
                "result.json".to_owned()
            ],
            "{dir:?}"
        );
        let text = fs::read_to_string(dir.join(format!("out/plate_{output_plate}.gcode"))).unwrap();
        let lines = [
            "; filament_map_mode = ",
            "; filament_map = ",
            "; filament_map_2 = ",
            "; filament_nozzle_map = ",
            "; filament_volume_map = ",
        ]
        .map(|prefix| {
            text.lines()
                .find(|line| line.starts_with(prefix))
                .unwrap_or_else(|| panic!("missing {prefix:?} at {dir:?}"))
                .to_owned()
        });
        for line in expected {
            assert!(
                lines.iter().any(|actual| actual == line),
                "missing {line:?} at {dir:?}"
            );
        }
        (report, lines.to_vec())
    };
    let native = run("native", runner.bin());
    let ares = run("ares", Path::new(env!("CARGO_BIN_EXE_ares")));
    assert_eq!(native.1, ares.1, "{root:?}");
    assert_eq!(native.0, ares.0, "{root:?}");
}
