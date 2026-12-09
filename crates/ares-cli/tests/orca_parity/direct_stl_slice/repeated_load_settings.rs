use std::ffi::OsString;

use super::{OrcaRunner, Path, fs, inventory, normalized_gcode, normalized_report, preset_files};
use crate::{case_support::cli_no_check::run, runner::repo_root};

#[test]
fn repeated_settings_before_slice_match_native() {
    compare(|[machine, process], _| {
        vec![
            "--load-settings",
            machine,
            "--load-settings",
            process,
            "--slice",
            "0",
        ]
    });
}

#[test]
fn repeated_settings_after_slice_match_native() {
    compare(|[machine, process], _| {
        vec![
            "--slice",
            "0",
            "--load-settings",
            machine,
            "--load-settings",
            process,
        ]
    });
}

#[test]
fn repeated_settings_on_either_side_of_slice_match_native() {
    compare(|[machine, process], _| {
        vec![
            "--load-settings",
            machine,
            "--slice",
            "0",
            "--load-settings",
            process,
        ]
    });
}

#[test]
fn joined_settings_before_slice_match_native() {
    compare(|_, joined| vec!["--load-settings", joined, "--slice", "0"]);
}

#[test]
fn joined_settings_after_slice_match_native() {
    compare(|_, joined| vec!["--slice", "0", "--load-settings", joined]);
}

fn compare(actions: impl for<'a> FnOnce([&'a str; 2], &'a str) -> Vec<&'a str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let presets = preset_files(root, "BBL", "Bambu Lab X1 Carbon 0.4 nozzle");
    let stl = root.join("3mf-export.stl");
    fs::copy(repo_root().join("tests/parity/cube10.stl"), &stl).unwrap();
    let joined = presets[..2].join(";");
    let mut argv = actions([&presets[0], &presets[1]], &joined);
    argv.extend(["--outputdir", "out", "--load-filaments", &presets[2]]);
    let argv = argv
        .into_iter()
        .map(OsString::from)
        .chain([stl.into_os_string()])
        .collect::<Vec<_>>();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let native = run(runner.bin(), root, "native", &argv);
    let native_dir = root.join("native/cwd/out");
    let expected = ["plate_1.gcode", "result.json"];
    assert_eq!(native.status.code(), Some(0), "Native exit at {root:?}");
    assert_eq!(
        inventory(&native_dir),
        expected,
        "Native inventory at {root:?}"
    );
    let report = normalized_report(&native_dir);
    assert_eq!(report["return_code"], 0);
    assert_eq!(report["plate_index"], 0);
    assert_eq!(report["sliced_plates"][0]["id"], 1);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    let ares_dir = root.join("ares/cwd/out");
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "Ares exit at {root:?}: {}",
        String::from_utf8_lossy(&ares.stderr)
    );
    assert_eq!(inventory(&ares_dir), expected, "Ares inventory at {root:?}");
    assert_eq!(
        normalized_report(&ares_dir),
        report,
        "whole report at {root:?}"
    );
    assert!(
        normalized_gcode(&ares_dir.join("plate_1.gcode"))
            == normalized_gcode(&native_dir.join("plate_1.gcode")),
        "whole G-code at {root:?}"
    );
}
