#![cfg(target_os = "linux")]

use std::{fs, path::Path};

use serde_json::json;

use super::super::direct_stl_slice::{inventory, normalized_report};
use super::{OrcaRunner, invoke, uptodate::installed_ares};
use crate::runner::repo_root;

const EMPTY_FIXTURE: &str = "tests/parity/three-mf-geometry-import/bambu-boundary-absent.3mf";
const SAVED: &str = "saved.3mf";
const ARCHIVE: &str = "out.3mf";
const MESSAGE: &str = "The supplied file couldn't be read because it's empty.";
const REPORT_ERROR: &str = "The input model file to the slicer can not be parsed.";
const STDOUT: &[u8] = b"run found error, return -6, exit...\n";

#[derive(Clone, Copy)]
struct Replacement {
    settings: bool,
    filaments: bool,
}

struct Presets {
    machine: Vec<u8>,
    process: Vec<u8>,
    filament: Vec<u8>,
}

#[test]
fn saved_empty_embedded_presets_matrix_matches_native() {
    run_matrix(Replacement {
        settings: false,
        filaments: false,
    });
}

#[test]
fn saved_empty_settings_replacement_matrix_matches_native() {
    run_matrix(Replacement {
        settings: true,
        filaments: false,
    });
}

#[test]
fn saved_empty_filaments_replacement_matrix_matches_native() {
    run_matrix(Replacement {
        settings: false,
        filaments: true,
    });
}

#[test]
fn saved_empty_combined_replacement_matrix_matches_native() {
    run_matrix(Replacement {
        settings: true,
        filaments: true,
    });
}

fn run_matrix(replacement: Replacement) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let ares = installed_ares(root);
    let saved = native_saved_empty(&runner, root);
    let presets = native_presets(root);
    for outputdir in [false, true] {
        check(
            (&runner, &ares, root),
            (&saved, &presets),
            replacement,
            outputdir,
        );
    }
}

fn native_saved_empty(runner: &OrcaRunner, root: &Path) -> Vec<u8> {
    let cwd = root.join("fixture/save/cwd");
    fs::create_dir_all(&cwd).unwrap();
    let fixture = repo_root().join(EMPTY_FIXTURE);
    let argv = ["--export-3mf", SAVED, fixture.to_str().unwrap()];
    assert_eq!(
        invoke(runner.bin(), &cwd, &argv),
        Some(0),
        "Native resave of {EMPTY_FIXTURE}"
    );
    fs::read(cwd.join(SAVED)).unwrap()
}

fn native_presets(root: &Path) -> Presets {
    let dir = root.join("fixture/presets");
    fs::create_dir_all(&dir).unwrap();
    super::super::export_stl::write_native_presets(&dir);
    Presets {
        machine: fs::read(dir.join("machine.json")).unwrap(),
        process: fs::read(dir.join("process.json")).unwrap(),
        filament: fs::read(dir.join("filament.json")).unwrap(),
    }
}

fn check(
    (runner, ares_bin, root): (&OrcaRunner, &Path, &Path),
    (saved, presets): (&[u8], &Presets),
    replacement: Replacement,
    outputdir: bool,
) {
    let label = format!(
        "empty-{}{}-outputdir-{outputdir}",
        u8::from(replacement.settings),
        u8::from(replacement.filaments),
    );
    let case = root.join(&label);
    let input_dir = case.join("input");
    let input = input_dir.join(SAVED);
    fs::create_dir_all(&input_dir).unwrap();
    fs::write(&input, saved).unwrap();
    let native_cwd = case.join("native/cwd");
    let ares_cwd = case.join("ares/cwd");
    for cwd in [&native_cwd, &ares_cwd] {
        fs::create_dir_all(cwd).unwrap();
        if replacement.settings {
            fs::write(cwd.join("machine.json"), &presets.machine).unwrap();
            fs::write(cwd.join("process.json"), &presets.process).unwrap();
        }
        if replacement.filaments {
            fs::write(cwd.join("filament.json"), &presets.filament).unwrap();
        }
        if outputdir {
            fs::create_dir(cwd.join("out")).unwrap();
        }
    }
    let input_arg = input.to_str().unwrap();
    let mut argv = vec!["--debug", "0", "--slice", "1"];
    if outputdir {
        argv.extend(["--outputdir", "out"]);
    }
    argv.extend(["--export-3mf", ARCHIVE]);
    if replacement.settings {
        argv.extend(["--load-settings", "machine.json;process.json"]);
    }
    if replacement.filaments {
        argv.extend(["--load-filaments", "filament.json"]);
    }
    argv.push(input_arg);

    assert_eq!(
        invoke(runner.bin(), &native_cwd, &argv),
        Some(250),
        "{label} Native"
    );
    assert_eq!(
        invoke(ares_bin, &ares_cwd, &argv),
        Some(250),
        "{label} Ares"
    );

    let read_log = |cwd: &Path, name: &str| fs::read(cwd.parent().unwrap().join(name)).unwrap();
    let native_stdout = read_log(&native_cwd, "stdout.log");
    let ares_stdout = read_log(&ares_cwd, "stdout.log");
    assert_eq!(native_stdout.as_slice(), STDOUT, "{label} Native stdout");
    assert_eq!(ares_stdout, native_stdout, "{label} stdout");
    let native_stderr = read_log(&native_cwd, "stderr.log");
    let ares_stderr = read_log(&ares_cwd, "stderr.log");
    let expected_stderr = format!("{}: {MESSAGE}\n", input.display());
    assert_eq!(
        native_stderr.as_slice(),
        expected_stderr.as_bytes(),
        "{label} Native stderr"
    );
    assert_eq!(ares_stderr, native_stderr, "{label} stderr");

    let native_report_dir = if outputdir {
        native_cwd.join("out")
    } else {
        native_cwd.clone()
    };
    let ares_report_dir = if outputdir {
        ares_cwd.join("out")
    } else {
        ares_cwd.clone()
    };
    let native_report = normalized_report(&native_report_dir);
    assert_eq!(native_report["return_code"], -6, "{label} return_code");
    assert_eq!(
        native_report["error_string"], REPORT_ERROR,
        "{label} error_string"
    );
    assert_eq!(native_report["plate_index"], 0, "{label} plate_index");
    assert_eq!(native_report["warnings"], json!([]), "{label} warnings");
    assert_eq!(
        normalized_report(&ares_report_dir),
        native_report,
        "{label} report"
    );

    let mut expected = Vec::new();
    if replacement.settings {
        expected.extend(["machine.json".to_owned(), "process.json".to_owned()]);
    }
    if replacement.filaments {
        expected.push("filament.json".to_owned());
    }
    if outputdir {
        expected.push("out".to_owned());
    } else {
        expected.push("result.json".to_owned());
    }
    expected.sort_unstable();
    assert_eq!(inventory(&native_cwd), expected, "{label} Native inventory");
    assert_eq!(inventory(&ares_cwd), expected, "{label} Ares inventory");
    if outputdir {
        let result = vec!["result.json".to_owned()];
        assert_eq!(
            inventory(&native_report_dir),
            result,
            "{label} Native outputdir"
        );
        assert_eq!(
            inventory(&ares_report_dir),
            result,
            "{label} Ares outputdir"
        );
    }
    assert_eq!(
        inventory(&input_dir),
        vec![SAVED.to_owned()],
        "{label} input"
    );
    assert_eq!(fs::read(&input).unwrap(), saved, "{label} input unchanged");
}
