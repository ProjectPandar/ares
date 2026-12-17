use std::{fs, path::Path};

use super::saved_template::artifact_dir;
use crate::{
    case_support::{cli_no_check::inventory, invoke_cli},
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const MK4: &str = "tests/parity/adaptive-cubic-bodies/mk4-stock.3mf";
const CIRCLE: &str =
    ".generated-fixtures/tests/parity/validation/print-volume-stock-circle-inward.3mf";
const PRESETS: &str = "tests/parity/direct-stl-process-compatibility";

#[derive(Clone, Copy)]
enum Input {
    PrintedMass,
    PrintableArea,
    DirectStl,
}

#[derive(Clone, Copy)]
enum Obstacle {
    BlockedTemporary,
    MissingGrandparent,
    TargetDirectory,
}

#[test]
fn saved_printed_mass_blocked_temporary_matches_native() {
    compare(Input::PrintedMass, Obstacle::BlockedTemporary, 156);
}

#[test]
fn saved_printed_mass_missing_grandparent_matches_native() {
    compare(Input::PrintedMass, Obstacle::MissingGrandparent, 156);
}

#[test]
fn saved_printed_mass_target_directory_matches_native() {
    compare(Input::PrintedMass, Obstacle::TargetDirectory, 156);
}

#[test]
fn saved_printable_area_blocked_temporary_matches_native() {
    compare(Input::PrintableArea, Obstacle::BlockedTemporary, 156);
}

#[test]
fn saved_printable_area_missing_grandparent_matches_native() {
    compare(Input::PrintableArea, Obstacle::MissingGrandparent, 156);
}

#[test]
fn saved_printable_area_target_directory_matches_native() {
    compare(Input::PrintableArea, Obstacle::TargetDirectory, 156);
}

#[test]
fn direct_stl_blocked_temporary_matches_native() {
    compare(Input::DirectStl, Obstacle::BlockedTemporary, 156);
}

#[test]
fn direct_stl_missing_grandparent_matches_native() {
    compare(Input::DirectStl, Obstacle::MissingGrandparent, 156);
}

#[test]
fn direct_stl_target_directory_matches_native() {
    compare(Input::DirectStl, Obstacle::TargetDirectory, 154);
}

fn compare(input: Input, obstacle: Obstacle, expected_exit: i32) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir("retained-write-obstacle-");
    let saved = match input {
        Input::PrintedMass => Some(resave(&runner, &root, &repo_root().join(MK4))),
        Input::PrintableArea => Some(resave(&runner, &root, &repo_root().join(CIRCLE))),
        Input::DirectStl => None,
    };
    let outputdir = match obstacle {
        Obstacle::MissingGrandparent => "missing/out",
        _ => "out",
    };
    let argv = match input {
        Input::PrintedMass => vec![
            "--slice",
            "1",
            "--outputdir",
            outputdir,
            "--machine-max-printed-mass",
            "0.5",
            "saved.3mf",
        ],
        Input::PrintableArea => {
            vec!["--slice", "1", "--outputdir", outputdir, "saved.3mf"]
        }
        Input::DirectStl => vec![
            "--slice",
            "0",
            "--arrange",
            "0",
            "--outputdir",
            outputdir,
            "--load-settings",
            "machine.json;process.json",
            "--load-filaments",
            "filament.json",
            "--machine-max-printed-mass",
            "0.5",
            "cube10.stl",
        ],
    };
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    for (engine, cwd, bin) in [
        ("native", &native_cwd, runner.bin().as_path()),
        ("ares", &ares_cwd, Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        prepare(cwd, obstacle);
        match &saved {
            Some(saved) => fs::write(cwd.join("saved.3mf"), saved).unwrap(),
            None => copy_presets(cwd),
        }
        assert_eq!(
            invoke_cli(bin, cwd, &argv),
            Some(expected_exit),
            "{engine}: {root:?}"
        );
    }
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(root.join("native").join(channel)).unwrap(),
            fs::read(root.join("ares").join(channel)).unwrap(),
            "{channel}: {root:?}"
        );
    }
    assert_eq!(
        inventory(&ares_cwd),
        inventory(&native_cwd),
        "inventory: {root:?}"
    );
    let native_log = native_cwd.join("00000.log");
    assert!(native_log.is_file(), "Native log missing: {root:?}");
    assert_eq!(
        fs::read(ares_cwd.join("00000.log")).unwrap(),
        fs::read(&native_log).unwrap(),
        "log: {root:?}"
    );
    let native_report = native_cwd.join("out/result.json");
    let ares_report = ares_cwd.join("out/result.json");
    assert_eq!(
        native_report.is_file(),
        ares_report.is_file(),
        "report presence: {root:?}"
    );
    if native_report.is_file() {
        assert_eq!(
            result_comparison_bytes(&fs::read(&ares_report).unwrap()),
            result_comparison_bytes(&fs::read(&native_report).unwrap()),
            "report: {root:?}"
        );
    }
    compare_destination_directory(&native_cwd, &ares_cwd, &root);
}

fn prepare(cwd: &Path, obstacle: Obstacle) {
    fs::create_dir_all(cwd).unwrap();
    match obstacle {
        Obstacle::BlockedTemporary => {
            fs::create_dir_all(cwd.join("out/plate_1.gcode.tmp")).unwrap()
        }
        Obstacle::MissingGrandparent => {}
        Obstacle::TargetDirectory => fs::create_dir_all(cwd.join("out/plate_1.gcode")).unwrap(),
    }
}

fn copy_presets(cwd: &Path) {
    let presets = repo_root().join(PRESETS);
    for name in [
        "machine.json",
        "process.json",
        "filament.json",
        "cube10.stl",
    ] {
        fs::copy(presets.join(name), cwd.join(name)).unwrap();
    }
}

fn resave(runner: &OrcaRunner, root: &Path, source: &Path) -> Vec<u8> {
    let cwd = root.join("source/cwd");
    fs::create_dir_all(&cwd).unwrap();
    assert_eq!(
        invoke_cli(
            runner.bin(),
            &cwd,
            &["--export-3mf", "saved.3mf", source.to_str().unwrap()]
        ),
        Some(0),
        "{root:?}"
    );
    fs::read(cwd.join("saved.3mf")).unwrap()
}

fn compare_destination_directory(native_cwd: &Path, ares_cwd: &Path, root: &Path) {
    let destination = "out/plate_1.gcode";
    let native_dir = native_cwd.join(destination);
    if !native_dir.is_dir() {
        return;
    }
    let names = |cwd: &Path| {
        let mut names = fs::read_dir(cwd.join(destination))
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect::<Vec<_>>();
        names.sort_unstable();
        names
    };
    let native_names = names(native_cwd);
    let ares_names = names(ares_cwd);
    assert_eq!(native_names, ares_names, "destination files: {root:?}");
    for name in native_names {
        let native = fs::read(native_dir.join(&name)).unwrap();
        let ares = fs::read(ares_cwd.join(destination).join(&name)).unwrap();
        compare_ordered_bytes_generator_only(&native, &ares)
            .unwrap_or_else(|error| panic!("{root:?}: {error}"));
    }
}
