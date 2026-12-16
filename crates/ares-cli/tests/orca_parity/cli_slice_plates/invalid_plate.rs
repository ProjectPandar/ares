use std::{fs, path::Path};

use super::super::export_3mf_sliced::{invoke, write_saved_input};
use crate::{
    artifacts,
    load_settings_cli::preset_files,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const STDOUT: &[u8] = b"run found error, return -2, exit...\n";
const VENDOR: &str = "find_preset_vendor Could not find vendor for preset Creality Generic PLA\n";

#[test]
fn saved_one_plate_above_count_logs_invalid_plate() {
    saved_case(
        false,
        "2",
        &[],
        Some(("00000.log", "invalid plate id 2, total 1\n")),
    );
}

#[test]
fn saved_one_plate_negative_selector_logs_invalid_plate() {
    saved_case(
        false,
        "-1",
        &[],
        Some(("00000.log", "invalid plate id -1, total 1\n")),
    );
}

#[test]
fn saved_two_plate_above_count_logs_vendor_then_invalid_plate() {
    saved_case(
        true,
        "3",
        &[],
        Some((
            "00000.log",
            "find_preset_vendor Could not find vendor for preset Creality Generic PLA\ninvalid plate id 3, total 2\n",
        )),
    );
}

#[test]
fn saved_two_plate_negative_selector_logs_vendor_then_invalid_plate() {
    let expected = format!("{VENDOR}invalid plate id -1, total 2\n");
    saved_case(true, "-1", &[], Some(("00000.log", &expected)));
}

#[test]
fn saved_invalid_plate_debug_zero_suppresses_log() {
    saved_case(false, "2", &["--debug", "0"], None);
}

#[test]
fn saved_invalid_plate_logfile_redirects_log() {
    saved_case(
        false,
        "2",
        &["--debug", "1", "--logfile", "diag.log"],
        Some(("diag.log", "invalid plate id 2, total 1\n")),
    );
}

#[test]
fn direct_stl_negative_selector_logs_invalid_plate() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-slice-invalid-plate-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets_dir = root.join("presets");
    fs::create_dir(&presets_dir).unwrap();
    let presets = preset_files(&presets_dir, "Creality", "Creality Ender-3 0.4 nozzle");
    let settings = presets[..2].join(";");
    let filaments = presets[2..].join(";");
    let argv = [
        "--slice",
        "-1",
        "--outputdir",
        "out",
        "--load-settings",
        &settings,
        "--load-filaments",
        &filaments,
        "cube10.stl",
    ];
    let input = repo_root().join("tests/parity/cli-explicit-machine-limits/cube10.stl");
    compare(
        &runner,
        &root,
        &argv,
        &[("cube10.stl", &fs::read(input).unwrap())],
        Some(("00000.log", "invalid plate id -1, total 1\n")),
    );
}

fn saved_case(
    two_plates: bool,
    selection: &str,
    flags: &[&str],
    expected_log: Option<(&str, &str)>,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-slice-invalid-plate-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let source = root.join("source/cwd");
    fs::create_dir_all(&source).unwrap();
    let input = if two_plates {
        fs::copy(
            repo_root().join("tests/parity/custom-gcode-overview/two-plates.3mf"),
            source.join("source.3mf"),
        )
        .unwrap();
        assert_eq!(
            invoke(
                runner.bin(),
                &source,
                &["--arrange", "0", "--export-3mf", "saved.3mf", "source.3mf"],
            ),
            Some(0),
            "Native resave in {source:?}"
        );
        fs::read(source.join("saved.3mf")).unwrap()
    } else {
        write_saved_input(&runner, &source);
        fs::read(source.join("saved.3mf")).unwrap()
    };
    let mut argv = vec!["--slice", selection, "--outputdir", "out"];
    argv.extend_from_slice(flags);
    argv.push("saved.3mf");
    compare(
        &runner,
        &root,
        &argv,
        &[("saved.3mf", &input)],
        expected_log,
    );
}

fn compare(
    runner: &OrcaRunner,
    root: &Path,
    argv: &[&str],
    inputs: &[(&str, &[u8])],
    expected_log: Option<(&str, &str)>,
) {
    let native = root.join("native");
    let ares = root.join("ares");
    for (side, bin) in [
        (&native, runner.bin().as_path()),
        (&ares, Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        let cwd = side.join("cwd");
        fs::create_dir_all(cwd.join("out")).unwrap();
        for (name, bytes) in inputs {
            fs::write(cwd.join(name), bytes).unwrap();
        }
        assert_eq!(invoke(bin, &cwd, argv), Some(254), "{side:?}");
    }
    for channel in ["stdout.log", "stderr.log"] {
        assert_eq!(
            fs::read(native.join(channel)).unwrap(),
            fs::read(ares.join(channel)).unwrap(),
            "{channel}: {root:?}"
        );
    }
    assert_eq!(
        fs::read(native.join("stdout.log")).unwrap(),
        STDOUT,
        "{root:?}"
    );
    assert!(
        fs::read(native.join("stderr.log")).unwrap().is_empty(),
        "{root:?}"
    );
    let native_cwd = native.join("cwd");
    let ares_cwd = ares.join("cwd");
    match expected_log {
        Some((path, expected)) => {
            let log = fs::read(native_cwd.join(path)).unwrap_or_default();
            assert_eq!(
                String::from_utf8_lossy(&log),
                expected,
                "Native log in {root:?}"
            );
            assert_eq!(
                fs::read(ares_cwd.join(path)).unwrap_or_default(),
                log,
                "log bytes at {path}: {root:?}"
            );
            if path != "00000.log" {
                assert!(!ares_cwd.join("00000.log").exists(), "{root:?}");
            }
        }
        None => {
            assert!(!native_cwd.join("00000.log").exists(), "{root:?}");
            assert!(!ares_cwd.join("00000.log").exists(), "{root:?}");
        }
    }
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let report: serde_json::Value = serde_json::from_slice(&native_report).unwrap();
    assert_eq!(report["return_code"], -2, "{root:?}");
    assert_eq!(report["plate_index"], 0, "{root:?}");
    assert_eq!(
        report["error_string"], "Invalid parameters to the slicer.",
        "{root:?}"
    );
    assert!(report.get("sliced_plates").is_none(), "{root:?}");
    assert_eq!(
        result_comparison_bytes(&fs::read(ares_cwd.join("out/result.json")).unwrap()),
        result_comparison_bytes(&native_report),
        "whole result report: {root:?}"
    );
    let inventory = |side: &Path| {
        let text = fs::read_to_string(side.join("inventory.txt")).unwrap();
        assert!(!text.contains(".gcode"), "G-code in {side:?}: {text}");
        assert!(
            text.lines()
                .filter(|line| !line.starts_with("cwd/"))
                .all(|line| line.ends_with('/')),
            "temporary file in {side:?}: {text}"
        );
        let mut paths: Vec<String> = text
            .lines()
            .filter_map(|line| line.strip_prefix("cwd/"))
            .map(|line| line.split('\t').next().unwrap().to_owned())
            .collect();
        paths.sort_unstable();
        paths
    };
    assert_eq!(
        inventory(&native),
        inventory(&ares),
        "output inventory: {root:?}"
    );
}
