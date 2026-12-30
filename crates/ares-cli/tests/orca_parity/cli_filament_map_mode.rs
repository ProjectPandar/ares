use crate::runner::native_command::Command;
use std::{fs, path::Path};

use super::direct_stl_slice::{inventory, normalized_report};
use crate::{OrcaRunner, golden};

const MANUAL: &[u8] =
    include_bytes!("../../../../tests/parity/h2c-manual-hybrid/mixed-high-flow.3mf");
const AUTO: &[u8] = include_bytes!("../../../../tests/parity/h2c-auto-flush-hybrid/right-3-3.3mf");
const BED_TWO_PLATES: &[u8] =
    include_bytes!("../../../../tests/parity/validation/print-bed-two-plates.3mf");
const BED_TWO_PLATES_SKIP_POINTS_OFF: &[u8] =
    include_bytes!("../../../../tests/parity/validation/print-bed-two-plates-skip-points-off.3mf");
const HEAD: [&str; 2] = ["--filament-map", "2"];
const NOZZLE: [&str; 2] = ["--filament-nozzle-map", "4"];
const VOLUME: [&str; 2] = ["--filament-volume-map", "1"];
const LEFT_ONLY: [&str; 2] = ["--filament-printable", "1"];

#[test]
fn auto_for_flush_overrides_a_selected_manual_plate() {
    compare(MANUAL, "1", "Auto For Flush", &[], Ok((2, 1, 0)));
}

#[test]
fn auto_for_match_reaches_the_empty_ams_check_on_a_manual_plate() {
    compare(MANUAL, "1", "Auto For Match", &[], Err(-100));
}

#[test]
fn nozzle_manual_uses_all_three_maps_on_a_manual_plate() {
    compare(
        MANUAL,
        "1",
        "Nozzle Manual",
        &[HEAD, NOZZLE, VOLUME].concat(),
        Ok((2, 4, 1)),
    );
}

#[test]
fn selected_nozzle_manual_requires_an_explicit_volume_map() {
    compare(
        MANUAL,
        "1",
        "Nozzle Manual",
        &[HEAD, NOZZLE].concat(),
        Err(-2),
    );
}

#[test]
fn manual_selects_high_flow_on_an_automatic_plate() {
    compare(AUTO, "1", "Manual", &[HEAD, VOLUME].concat(), Ok((2, 4, 1)));
}

#[test]
fn auto_for_flush_can_move_off_a_disallowed_saved_head() {
    compare(MANUAL, "1", "Auto For Flush", &LEFT_ONLY, Ok((1, 0, 0)));
}

#[test]
fn manual_checks_the_explicit_head_on_an_automatic_plate() {
    compare(AUTO, "1", "Manual", &[LEFT_ONLY, HEAD].concat(), Err(-68));
}

#[test]
fn nozzle_manual_checks_the_explicit_head_on_an_automatic_plate() {
    compare(
        AUTO,
        "1",
        "Nozzle Manual",
        &[LEFT_ONLY, HEAD, NOZZLE, VOLUME].concat(),
        Err(-68),
    );
}

#[test]
fn missing_nozzle_manual_maps_take_precedence_over_a_disallowed_head() {
    compare(MANUAL, "1", "Nozzle Manual", &LEFT_ONLY, Err(-2));
}

#[test]
fn all_plates_nozzle_manual_uses_the_saved_volume_map() {
    compare(
        MANUAL,
        "0",
        "Nozzle Manual",
        &[HEAD, NOZZLE].concat(),
        Ok((2, 4, 1)),
    );
}

#[test]
fn all_plates_auto_for_flush_overrides_a_manual_plate() {
    compare(MANUAL, "0", "Auto For Flush", &[], Ok((2, 1, 0)));
}

#[test]
fn all_plates_nozzle_manual_requires_a_rack_even_with_explicit_maps() {
    compare(
        MANUAL,
        "0",
        "Nozzle Manual",
        &[HEAD, NOZZLE, VOLUME, ["--extruder-max-nozzle-count", "1,1"]].concat(),
        Err(-2),
    );
}

#[test]
fn explicit_manual_keeps_standard_flow_on_a_selected_manual_plate() {
    compare(MANUAL, "1", "Manual", &[], Ok((2, 1, 0)));
}

#[test]
fn explicit_auto_for_flush_keeps_an_automatic_plate_grouped() {
    compare(AUTO, "1", "Auto For Flush", &[], Ok((2, 1, 0)));
}

#[test]
fn no_rack_bed_two_plates_auto_for_match_matches_native() {
    compare_map_lines_and_report(
        BED_TWO_PLATES,
        "2",
        "Auto For Match",
        &[
            "; filament_map_mode = Auto For Match",
            "; filament_map = 2,1",
            "; filament_map_2 = 1,0",
            "; filament_nozzle_map = 1,0",
            "; filament_volume_map = 0,0",
        ],
    );
}

#[test]
fn nozzle_manual_whole_stream_keeps_stored_ams_counts() {
    compare_whole_stream_with_flags(
        MANUAL,
        "1",
        "Nozzle Manual",
        &[HEAD, NOZZLE, VOLUME].concat(),
    );
}

#[test]
fn no_rack_bed_two_plates_auto_for_flush_whole_stream_matches_native() {
    compare_whole_stream(BED_TWO_PLATES_SKIP_POINTS_OFF, "2", "Auto For Flush");
}

#[test]
fn no_rack_bed_two_plates_manual_whole_stream_matches_native() {
    compare_whole_stream(BED_TWO_PLATES_SKIP_POINTS_OFF, "2", "Manual");
}

#[test]
fn no_rack_bed_two_plates_auto_for_flush_control_matches_native() {
    compare_map_lines_and_report(
        BED_TWO_PLATES,
        "2",
        "Auto For Flush",
        &[
            "; filament_map_mode = Auto For Flush",
            "; filament_map = 2,1",
            "; filament_map_2 = 1,0",
            "; filament_nozzle_map = 1,0",
            "; filament_volume_map = 0,0",
        ],
    );
}

#[test]
fn no_rack_bed_two_plates_manual_control_matches_native() {
    compare_map_lines_and_report(
        BED_TWO_PLATES,
        "2",
        "Manual",
        &[
            "; filament_map_mode = Manual",
            "; filament_map = 1,1",
            "; filament_map_2 = 0,0",
            "; filament_nozzle_map = 0,0",
            "; filament_volume_map = 0,0",
        ],
    );
}

fn compare_whole_stream(project: &[u8], plate: &str, mode: &str) {
    compare_whole_stream_with_flags(project, plate, mode, &[]);
}

fn compare_whole_stream_with_flags(project: &[u8], plate: &str, mode: &str, flags: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    fs::write(root.join("input.3mf"), project).unwrap();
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
        let output = Command::new(bin)
            .current_dir(&dir)
            .args(args)
            .args(flags)
            .arg(root.join("input.3mf"))
            .output()
            .unwrap();
        fs::write(dir.join("stdout"), &output.stdout).unwrap();
        fs::write(dir.join("stderr"), &output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(0), "{dir:?}");
        assert_eq!(
            inventory(&out),
            [format!("plate_{plate}.gcode"), "result.json".to_owned()],
            "{dir:?}"
        );
        let gcode = fs::read(out.join(format!("plate_{plate}.gcode"))).unwrap();
        assert!(gcode.windows(4).any(|window| window == b"\nG1 "), "{dir:?}");
        let report = normalized_report(&out);
        assert_eq!(report["return_code"], 0, "{dir:?}");
        assert_eq!(
            report["plate_index"],
            plate.parse::<u32>().unwrap(),
            "{dir:?}"
        );
        (gcode, report)
    };
    let (native_gcode, native_report) = run("native", runner.bin());
    let (ares_gcode, ares_report) = run("ares", Path::new(env!("CARGO_BIN_EXE_ares")));
    assert_eq!(native_report, ares_report, "{root:?}");
    golden::compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
        .unwrap_or_else(|error| panic!("{error} at {root:?}"));
}

fn compare_map_lines_and_report(project: &[u8], plate: &str, mode: &str, expected: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    fs::write(root.join("input.3mf"), project).unwrap();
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
        let output = Command::new(bin)
            .current_dir(&dir)
            .args(args)
            .arg(root.join("input.3mf"))
            .output()
            .unwrap();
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
        let gcode = dir.join(format!("out/plate_{plate}.gcode"));
        assert_eq!(
            inventory(&out),
            vec![format!("plate_{plate}.gcode"), "result.json".to_owned()],
            "{dir:?}"
        );
        let text = fs::read_to_string(gcode).unwrap();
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

fn compare(
    project: &[u8],
    plate: &str,
    mode: &str,
    flags: &[&str],
    expected: Result<(u8, u8, u8), i32>,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    fs::write(root.join("input.3mf"), project).unwrap();
    let args = [
        "--slice",
        plate,
        "--filament-map-mode",
        mode,
        "--outputdir",
        "out",
    ];
    fs::write(
        root.join("args"),
        [args.as_slice(), flags].concat().join("\n"),
    )
    .unwrap();
    let run = |producer: &str, bin: &Path| {
        let dir = root.join(producer);
        let out = dir.join("out");
        fs::create_dir_all(&out).unwrap();
        let output = Command::new(bin)
            .current_dir(&dir)
            .args(args)
            .args(flags)
            .arg(root.join("input.3mf"))
            .output()
            .unwrap();
        fs::write(dir.join("stdout"), &output.stdout).unwrap();
        fs::write(dir.join("stderr"), &output.stderr).unwrap();
        let exit = output.status.code().unwrap();
        fs::write(dir.join("exit"), exit.to_string()).unwrap();
        let code = expected.err().unwrap_or(0);
        assert_eq!(exit, code & 255, "{dir:?}");
        let report = normalized_report(&out);
        assert_eq!(report["return_code"], code, "{dir:?}");
        if code == -100 {
            assert!(
                String::from_utf8_lossy(&output.stderr)
                    .contains("Empty ams filament in For-Match mode."),
                "{dir:?}"
            );
        }
        if expected.is_ok() {
            assert_eq!(inventory(&out), ["plate_1.gcode", "result.json"], "{dir:?}");
            assert_eq!(
                report["plate_index"],
                plate.parse::<u32>().unwrap(),
                "{dir:?}"
            );
        } else {
            assert_eq!(inventory(&out), ["result.json"], "{dir:?}");
            assert_eq!(report["plate_index"], 1, "{dir:?}");
            assert!(report.get("sliced_plates").is_none(), "{dir:?}");
        }
        report
    };
    let native = run("native", runner.bin());
    let ares = run("ares", Path::new(env!("CARGO_BIN_EXE_ares")));
    assert_eq!(native, ares, "{root:?}");
    if let Ok((head, nozzle, volume)) = expected {
        let native = fs::read_to_string(root.join("native/out/plate_1.gcode")).unwrap();
        for line in [
            format!("; filament_map_mode = {mode}"),
            format!("; filament_map = {head}"),
            format!("; filament_nozzle_map = {nozzle}"),
            format!("; filament_volume_map = {volume}"),
        ] {
            assert!(native.lines().any(|s| s == line), "{line} at {root:?}");
        }
        let ares = fs::read(root.join("ares/out/plate_1.gcode")).unwrap();
        golden::compare_ordered_bytes_generator_only(native.as_bytes(), &ares)
            .unwrap_or_else(|error| panic!("{error} at {root:?}"));
    }
}
