use std::{fs, path::Path, process::Command};

use super::direct_stl_slice::{inventory, normalized_report};
use crate::{
    OrcaRunner, artifacts, golden,
    runner::stages::{self, Stage},
};

const TWO_HEAD: &[u8] =
    include_bytes!("../../../../tests/parity/timelapse-photo-head-count/left-tall-off-empty.3mf");
const FIVE_HEAD: &[u8] = include_bytes!(
    "../../../../tests/parity/retraction-option-values/toolchange-length-default.3mf"
);

struct Expected {
    mode: &'static str,
    map: &'static str,
    map_2: &'static str,
    nozzles: &'static str,
    volumes: &'static str,
}

const TRIVIAL_MAP: Expected = Expected {
    mode: "Auto For Flush",
    map: "1,2",
    map_2: "0,1",
    nozzles: "0,1",
    volumes: "0,0",
};

#[test]
fn two_head_non_bbl_max_two_matches_native() {
    compare_success(TWO_HEAD, "2", &TRIVIAL_MAP);
}

#[test]
fn five_head_non_bbl_max_two_matches_native() {
    compare_success(FIVE_HEAD, "2", &TRIVIAL_MAP);
}

fn resave(runner: &OrcaRunner, project: &[u8]) -> std::path::PathBuf {
    let root = tempfile::Builder::new()
        .prefix("non-bbl-multi-extruder-")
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

fn compare_success(project: &[u8], max: &str, expected: &Expected) {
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
                ])
                .arg(root.join("saved.3mf")),
        );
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
