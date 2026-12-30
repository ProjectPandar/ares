//! Hand-written preset files on `--load-settings` and `--load-filaments`:
//! missing/empty names, a missing machine `printer_model`, an empty
//! `compatible_printers` entry and empty `type`
//! (`OrcaSlicer.cpp:2205-2269,2280-2370,3213,3345,6991-7005`;
//! `Preset.cpp:940-996`).

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use super::{normal_gcode, temp_root};
use crate::{
    case_support::cli_no_check::{inventory, run},
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const STOCK: &str = "tests/parity/adaptive-cubic-bodies/x1c-stock.3mf";
const FIXTURES: &str = "tests/parity/bbl-explicit-settings";

fn write_presets(root: &Path, target: &str, key: &str, value: Option<Value>) {
    let fixtures = repo_root().join(FIXTURES);
    for name in ["machine", "process", "pla"] {
        let source = fs::read_to_string(fixtures.join(format!("{name}.json"))).unwrap();
        let mut document: Value = serde_json::from_str(&source).unwrap();
        if name == target {
            let fields = document.as_object_mut().unwrap();
            match &value {
                Some(value) => {
                    fields.insert(key.to_owned(), value.clone());
                }
                None => {
                    fields.remove(key);
                }
            }
        }
        fs::write(
            root.join(format!("{name}.json")),
            serde_json::to_vec(&document).unwrap(),
        )
        .unwrap();
    }
}

fn preset_args() -> Vec<OsString> {
    [
        "--debug",
        "0",
        "--outputdir",
        "out",
        "--load-settings",
        "../machine.json;../process.json",
        "--load-filaments",
        "../pla.json",
        "--slice",
        "1",
        "../in.3mf",
    ]
    .map(OsString::from)
    .to_vec()
}

fn compare(runner: &OrcaRunner, label: &str, target: &str, key: &str, value: Option<Value>) {
    let root: PathBuf = temp_root(&format!("handwritten-{label}-"));
    write_presets(&root, target, key, value);
    fs::copy(repo_root().join(STOCK), root.join("in.3mf")).unwrap();
    let argv = preset_args();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares.status.code(), native.status.code(), "status {label}");
    assert_eq!(ares.stdout, native.stdout, "stdout {label}");
    assert_eq!(ares.stderr, native.stderr, "stderr {label}");
    let (native_cwd, ares_cwd) = (root.join("native/cwd"), root.join("ares/cwd"));
    assert_eq!(
        inventory(&ares_cwd),
        inventory(&native_cwd),
        "inventory {label}"
    );
    for relative in ["out/result.json", "out/plate_1.gcode"] {
        let (native_file, ares_file) = (native_cwd.join(relative), ares_cwd.join(relative));
        assert_eq!(
            ares_file.exists(),
            native_file.exists(),
            "{relative} existence {label}"
        );
        if !native_file.exists() {
            continue;
        }
        if relative.ends_with("result.json") {
            assert_eq!(
                result_comparison_bytes(&fs::read(&ares_file).unwrap()),
                result_comparison_bytes(&fs::read(&native_file).unwrap()),
                "result.json {label}"
            );
        } else {
            assert_eq!(
                normal_gcode(&ares_file),
                normal_gcode(&native_file),
                "gcode {label}"
            );
        }
    }
}

#[test]
fn missing_and_empty_machine_names_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare(&runner, "machine-name-missing", "machine", "name", None);
    compare(
        &runner,
        "machine-name-empty",
        "machine",
        "name",
        Some(json!("")),
    );
}

#[test]
fn missing_process_and_filament_names_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare(&runner, "process-name-missing", "process", "name", None);
    compare(&runner, "filament-name-missing", "pla", "name", None);
}

#[test]
fn empty_process_and_filament_names_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare(
        &runner,
        "process-name-empty",
        "process",
        "name",
        Some(json!("")),
    );
    compare(
        &runner,
        "filament-name-empty",
        "pla",
        "name",
        Some(json!("")),
    );
}

#[test]
fn machine_without_printer_model_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare(
        &runner,
        "machine-printer-model-missing",
        "machine",
        "printer_model",
        None,
    );
}

#[test]
fn process_with_empty_compatible_printer_entry_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    compare(
        &runner,
        "process-compatible-printers-empty-entry",
        "process",
        "compatible_printers",
        Some(json!([""])),
    );
}

#[test]
fn empty_type_diagnostics_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for target in ["machine", "process", "pla"] {
        compare(
            &runner,
            &format!("{target}-type-empty"),
            target,
            "type",
            Some(json!("")),
        );
    }
}
