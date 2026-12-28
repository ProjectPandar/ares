use std::{fs, path::Path, process::Command};

use super::direct_stl_slice::{inventory, normalized_report};
use crate::{
    OrcaRunner, artifacts, golden,
    runner::stages::{self, Stage},
};

const X1C_STOCK: &[u8] =
    include_bytes!("../../../../tests/parity/adaptive-cubic-bodies/x1c-stock.3mf");
const X1C_TWO: &[u8] =
    include_bytes!("../../../../tests/parity/bbl-jerk-tail-precision/stock-control.3mf");
const MK4_STOCK: &[u8] =
    include_bytes!("../../../../tests/parity/adaptive-cubic-bodies/mk4-stock.3mf");
const MK4_TWO: &[u8] =
    include_bytes!("../../../../tests/parity/mk4-layer-change/mk4base-no-tower.3mf");
const K1_TWO: &[u8] = include_bytes!(
    "../../../../tests/parity/unclear-travel-lift-cancellation/unclear-after-lift.3mf"
);
const ENDER_THREE: &[u8] = include_bytes!("../../../../tests/parity/bed-type-selection/empty.3mf");
const P1S_ONE: &[u8] =
    include_bytes!("../../../../tests/parity/unknown-key-config-block/p1s-bylayer-control.3mf");
const P1S_TWO: &[u8] =
    include_bytes!("../../../../tests/parity/mm-flush-into-infill-labels/base.3mf");
const A1_MINI_TWO: &[u8] = include_bytes!(
    "../../../../tests/parity/traditional-timelapse-tower-layer/a1-mini-two-slots.3mf"
);

struct Expected {
    mode: &'static str,
    map: &'static str,
    map_2: &'static str,
    nozzles: &'static str,
    volumes: &'static str,
}

fn expected(
    mode: &'static str,
    map: &'static str,
    map_2: &'static str,
    nozzles: &'static str,
    volumes: &'static str,
) -> Expected {
    Expected {
        mode,
        map,
        map_2,
        nozzles,
        volumes,
    }
}

#[test]
fn x1c_single_extruder_max_two_matches_native() {
    compare_success(
        X1C_STOCK,
        "2",
        None,
        expected("Auto For Flush", "1", "0", "0", "0"),
    );
}

#[test]
fn x1c_two_filament_max_two_matches_native() {
    compare_success(
        X1C_TWO,
        "2",
        None,
        expected("Auto For Flush", "1,1", "0,0", "0,0", "0,0"),
    );
}

#[test]
fn x1c_two_filament_max_three_matches_native() {
    compare_success(
        X1C_TWO,
        "3",
        None,
        expected("Auto For Flush", "1,1", "0,0", "0,0", "0,0"),
    );
}

#[test]
fn x1c_two_filament_named_maxima_match_native() {
    compare_success(
        X1C_TWO,
        "2,2",
        None,
        expected("Auto For Flush", "1,1", "0,0", "0,0", "0,0"),
    );
}

#[test]
fn x1c_two_filament_manual_matches_native() {
    compare_success(
        X1C_TWO,
        "2",
        Some("Manual"),
        expected("Manual", "1,1", "0,0", "0,0", "0,0"),
    );
}

#[test]
fn mk4_single_extruder_max_two_matches_native() {
    compare_success(
        MK4_STOCK,
        "2",
        None,
        expected("Auto For Flush", "1", "0", "0", "0"),
    );
}

#[test]
fn mk4_single_extruder_max_three_matches_native() {
    compare_success(
        MK4_STOCK,
        "3",
        None,
        expected("Auto For Flush", "1", "0", "0", "0"),
    );
}

#[test]
fn mk4_two_filament_splits_nozzles_like_native() {
    compare_success(
        MK4_TWO,
        "2",
        None,
        expected("Auto For Flush", "1,1", "0,0", "0,1", "0,0"),
    );
}

#[test]
fn k1_two_filament_splits_nozzles_like_native() {
    compare_success(
        K1_TWO,
        "2",
        None,
        expected("Auto For Flush", "1,1", "0,0", "0,1", "0,0"),
    );
}

#[test]
fn ender_three_max_two_matches_native() {
    compare_success(
        ENDER_THREE,
        "2",
        None,
        expected("Auto For Flush", "1,1", "0,0", "0,0", "0,0"),
    );
}

#[test]
fn p1s_single_extruder_max_two_matches_native() {
    compare_success(
        P1S_ONE,
        "2",
        None,
        expected("Auto For Flush", "1", "0", "0", "0"),
    );
}

#[test]
fn p1s_two_filament_splits_nozzles_like_native() {
    compare_success(
        P1S_TWO,
        "2",
        None,
        expected("Auto For Flush", "1,1", "0,0", "1,0", "0,0"),
    );
}

#[test]
fn a1_mini_two_filament_splits_nozzles_like_native() {
    compare_success(
        A1_MINI_TWO,
        "2",
        None,
        expected("Auto For Flush", "1,1", "0,0", "1,0", "0,0"),
    );
}

#[test]
fn x1c_single_extruder_match_reports_empty_ams_like_native() {
    compare_match_failure(X1C_STOCK, "2");
}

#[test]
fn x1c_two_filament_match_reports_empty_ams_like_native() {
    compare_match_failure(X1C_TWO, "2");
}

#[test]
fn mk4_single_extruder_match_reports_empty_ams_like_native() {
    compare_match_failure(MK4_STOCK, "2");
}

fn resave(runner: &OrcaRunner, project: &[u8]) -> std::path::PathBuf {
    let root = tempfile::Builder::new()
        .prefix("single-extruder-nozzle-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    fs::write(root.join("stock.3mf"), project).unwrap();
    stages::run_live(
        runner.bin(),
        ["--export-3mf", "saved.3mf", "stock.3mf"].map(str::to_owned),
        Stage::Export,
        &root,
    )
    .unwrap();
    root
}

fn compare_success(project: &[u8], max: &str, mode: Option<&str>, expected: Expected) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = resave(&runner, project);
    let run = |producer: &str, bin: &Path| {
        let dir = root.join(producer);
        let out = dir.join("out");
        fs::create_dir_all(&out).unwrap();
        let mut command = Command::new(bin);
        command.current_dir(&dir).args([
            "--slice",
            "1",
            "--outputdir",
            "out",
            "--extruder-max-nozzle-count",
            max,
        ]);
        if let Some(mode) = mode {
            command.args(["--filament-map-mode", mode]);
        }
        let output = crate::runner::native_command::output(command.arg(root.join("saved.3mf")));
        fs::write(dir.join("stdout"), &output.stdout).unwrap();
        fs::write(dir.join("stderr"), &output.stderr).unwrap();
        assert_eq!(
            output.status.code(),
            Some(0),
            "{dir:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report = normalized_report(&out);
        assert_eq!(report["return_code"], 0, "{dir:?}");
        assert_eq!(report["plate_index"], 1, "{dir:?}");
        assert_eq!(inventory(&out), ["plate_1.gcode", "result.json"], "{dir:?}");
        let text = fs::read_to_string(out.join("plate_1.gcode")).unwrap();
        let lines = [
            (
                "; extruder_max_nozzle_count = ",
                format!("; extruder_max_nozzle_count = {max}"),
            ),
            (
                "; filament_map_mode = ",
                format!("; filament_map_mode = {}", expected.mode),
            ),
            (
                "; filament_map = ",
                format!("; filament_map = {}", expected.map),
            ),
            (
                "; filament_map_2 = ",
                format!("; filament_map_2 = {}", expected.map_2),
            ),
            (
                "; filament_nozzle_map = ",
                format!("; filament_nozzle_map = {}", expected.nozzles),
            ),
            (
                "; filament_volume_map = ",
                format!("; filament_volume_map = {}", expected.volumes),
            ),
        ]
        .map(|(prefix, wanted)| {
            let actual = text
                .lines()
                .find(|line| line.starts_with(prefix))
                .unwrap_or_else(|| panic!("missing {prefix:?} at {dir:?}"))
                .to_owned();
            assert_eq!(actual, wanted, "{dir:?}");
            actual
        });
        (report, lines)
    };
    let native = run("native", runner.bin());
    let ares = run("ares", Path::new(env!("CARGO_BIN_EXE_ares")));
    assert_eq!(native.0, ares.0, "{root:?}");
    assert_eq!(native.1, ares.1, "{root:?}");
    let native = fs::read(root.join("native/out/plate_1.gcode")).unwrap();
    let ares = fs::read(root.join("ares/out/plate_1.gcode")).unwrap();
    golden::compare_ordered_bytes_generator_only(&native, &ares)
        .unwrap_or_else(|error| panic!("{error} at {root:?}"));
}

fn compare_match_failure(project: &[u8], max: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = resave(&runner, project);
    let run = |producer: &str, bin: &Path| {
        let dir = root.join(producer);
        let out = dir.join("out");
        fs::create_dir_all(&out).unwrap();
        let output = crate::runner::native_command::output(
            Command::new(bin)
                .current_dir(&dir)
                .args([
                    "--slice",
                    "1",
                    "--outputdir",
                    "out",
                    "--extruder-max-nozzle-count",
                    max,
                    "--filament-map-mode",
                    "Auto For Match",
                ])
                .arg(root.join("saved.3mf")),
        );
        fs::write(dir.join("stdout"), &output.stdout).unwrap();
        fs::write(dir.join("stderr"), &output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(156), "{dir:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr)
                .contains("Empty ams filament in For-Match mode."),
            "{dir:?}"
        );
        let report = normalized_report(&out);
        assert_eq!(report["return_code"], -100, "{dir:?}");
        assert_eq!(report["plate_index"], 1, "{dir:?}");
        assert!(report.get("sliced_plates").is_none(), "{dir:?}");
        assert_eq!(inventory(&out), ["result.json"], "{dir:?}");
        report
    };
    let native = run("native", runner.bin());
    let ares = run("ares", Path::new(env!("CARGO_BIN_EXE_ares")));
    assert_eq!(native, ares, "{root:?}");
}
