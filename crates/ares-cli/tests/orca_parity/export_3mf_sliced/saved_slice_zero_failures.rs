#![cfg(target_os = "linux")]

use std::{fs, path::Path};

use serde_json::json;

use super::super::super::direct_stl_slice::{inventory, normalized_report};
use super::super::{OrcaRunner, invoke, uptodate::installed_ares};
use crate::runner::repo_root;

const STL_FIXTURE: &str = "tests/parity/inspect-paint-tiny/tiny-cube.stl";
const PROFILES: &str = "OrcaSlicer/resources/profiles/Snapmaker";
const MACHINE: &str = "machine/Snapmaker U1 (0.4 nozzle).json";
const PROCESS: &str = "process/0.20 Standard @Snapmaker U1 (0.4 nozzle).json";
const FILAMENT: &str = "filament/Generic PETG @U1 0.4 nozzle.json";
const SAVED: &str = "saved.3mf";
const ARCHIVE: &str = "out.3mf";
const MESSAGE: &str = "The plate has nothing to slice: it is empty, or no object on it is both printable and fully inside the print volume.";
const STDOUT: &[u8] = b"run found error, return -50, exit...\n";

#[derive(Clone, Copy)]
struct Replacement {
    settings: bool,
    filaments: bool,
}

struct Presets {
    machine: String,
    process: String,
    filament: String,
}

#[test]
fn saved_empty_selector_zero_embedded_presets_matches_native() {
    run_matrix(Replacement {
        settings: false,
        filaments: false,
    });
}

#[test]
fn saved_empty_selector_zero_settings_replacement_matches_native() {
    run_matrix(Replacement {
        settings: true,
        filaments: false,
    });
}

#[test]
fn saved_empty_selector_zero_filaments_replacement_matches_native() {
    run_matrix(Replacement {
        settings: false,
        filaments: true,
    });
}

#[test]
fn saved_empty_selector_zero_combined_replacement_matches_native() {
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
    let presets = native_presets();
    for outputdir in [false, true] {
        for min_save in [false, true] {
            check(
                (&runner, &ares, root),
                (&saved, &presets),
                replacement,
                (outputdir, min_save),
            );
        }
    }
}

fn native_saved_empty(runner: &OrcaRunner, root: &Path) -> Vec<u8> {
    let cwd = root.join("fixture/save/cwd");
    fs::create_dir_all(&cwd).unwrap();
    fs::copy(repo_root().join(STL_FIXTURE), cwd.join("tiny-cube.stl")).unwrap();
    let profiles = repo_root().join(PROFILES);
    let machine = profiles.join(MACHINE);
    let process = profiles.join(PROCESS);
    let filament = profiles.join(FILAMENT);
    let settings = format!("{};{}", machine.display(), process.display());
    let argv = [
        "--load-settings",
        &settings,
        "--load-filaments",
        filament.to_str().unwrap(),
        "--export-3mf",
        SAVED,
        "tiny-cube.stl",
    ];
    assert_eq!(
        invoke(runner.bin(), &cwd, &argv),
        Some(0),
        "Native resave of {STL_FIXTURE}"
    );
    fs::read(cwd.join(SAVED)).unwrap()
}

fn native_presets() -> Presets {
    let dir = repo_root().join(PROFILES);
    Presets {
        machine: dir.join(MACHINE).to_str().unwrap().to_owned(),
        process: dir.join(PROCESS).to_str().unwrap().to_owned(),
        filament: dir.join(FILAMENT).to_str().unwrap().to_owned(),
    }
}

fn check(
    (runner, ares_bin, root): (&OrcaRunner, &Path, &Path),
    (saved, presets): (&[u8], &Presets),
    replacement: Replacement,
    (outputdir, min_save): (bool, bool),
) {
    let label = format!(
        "empty-slice0-{}{}-out{}-min{}",
        u8::from(replacement.settings),
        u8::from(replacement.filaments),
        u8::from(outputdir),
        u8::from(min_save),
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
        if outputdir {
            fs::create_dir(cwd.join("out")).unwrap();
        }
    }
    let input_arg = input.to_str().unwrap();
    let settings = format!("{};{}", presets.machine, presets.process);
    let mut argv = vec!["--debug", "0", "--slice", "0"];
    if outputdir {
        argv.extend(["--outputdir", "out"]);
    }
    if min_save {
        argv.push("--min-save");
    }
    argv.extend(["--export-3mf", ARCHIVE]);
    if replacement.settings {
        argv.extend(["--load-settings", &settings]);
    }
    if replacement.filaments {
        argv.extend(["--load-filaments", &presets.filament]);
    }
    argv.push(input_arg);
    assert_eq!(
        invoke(runner.bin(), &native_cwd, &argv),
        Some(206),
        "{label} Native"
    );
    assert_eq!(
        invoke(ares_bin, &ares_cwd, &argv),
        Some(206),
        "{label} Ares"
    );

    let read_log = |cwd: &Path, name: &str| fs::read(cwd.parent().unwrap().join(name)).unwrap();
    for (prefix, cwd) in [("Native", &native_cwd), ("Ares", &ares_cwd)] {
        assert_eq!(
            read_log(cwd, "stdout.log").as_slice(),
            STDOUT,
            "{label} {prefix} stdout"
        );
        assert!(
            read_log(cwd, "stderr.log").is_empty(),
            "{label} {prefix} stderr"
        );
    }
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
    assert_eq!(native_report["return_code"], -50, "{label} return_code");
    assert_eq!(
        native_report["error_string"], MESSAGE,
        "{label} error_string"
    );
    assert_eq!(native_report["plate_index"], 1, "{label} plate_index");
    assert_eq!(native_report["warnings"], json!([]), "{label} warnings");
    assert_eq!(
        normalized_report(&ares_report_dir),
        native_report,
        "{label} report"
    );

    let expected = vec![if outputdir {
        "out".to_owned()
    } else {
        "result.json".to_owned()
    }];
    for cwd in [&native_cwd, &ares_cwd] {
        let mut files = inventory(cwd);
        files.retain(|file| file != "00000.log");
        assert_eq!(files, expected, "{label} inventory in {cwd:?}");
        assert!(!cwd.join(ARCHIVE).exists(), "{label} archive in {cwd:?}");
    }
    if outputdir {
        for dir in [&native_report_dir, &ares_report_dir] {
            assert_eq!(
                inventory(dir),
                vec!["result.json".to_owned()],
                "{label} report dir"
            );
        }
    }
    assert_eq!(fs::read(&input).unwrap(), saved, "{label} input unchanged");
}
