//! Saved project report snapshot after compatibility checks (OrcaSlicer.cpp:3005).
use std::{ffi::OsString, fs, path::Path};

use serde_json::{Value, json};

use super::{
    super::cli_no_check::{gcode, inventory, run},
    replacement_preset,
};
use crate::{
    load_settings_cli::preset_files,
    native_wall_clock::result_comparison_bytes,
    runner::{self, OrcaRunner},
};

const KEY: &str = "upward_compatible_machine";

#[derive(Clone, Copy)]
enum Presets {
    Saved,
    Filament,
    All,
}

#[test]
fn saved_upward_selected_plate_with_filament_matches_native() {
    compare("1", Presets::Filament, None);
}

#[test]
fn saved_upward_all_plates_with_filament_matches_native() {
    compare("0", Presets::Filament, None);
}

#[test]
fn saved_upward_selected_plate_uses_original_list_with_replacements() {
    compare("1", Presets::All, Some(original_list()));
}

#[test]
fn saved_upward_all_plates_use_original_list_with_replacements() {
    compare("0", Presets::All, Some(original_list()));
}

#[test]
fn saved_upward_empty_original_list_stays_absent_with_replacements() {
    compare("1", Presets::All, Some(json!([])));
}

#[test]
fn saved_upward_without_replacements_matches_native() {
    compare("1", Presets::Saved, None);
}

fn original_list() -> Value {
    json!(["Bambu Lab A1 0.4 nozzle", "Bambu Lab P1S 0.4 nozzle"])
}

fn compare(plate: &str, presets: Presets, original: Option<Value>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let files = preset_files(root, "BBL", "Bambu Lab X1 Carbon 0.4 nozzle");
    let supplied: Value = serde_json::from_slice(&fs::read(&files[0]).unwrap()).unwrap();
    assert!(!supplied[KEY].as_array().unwrap().is_empty());
    let machine = if let Some(list) = &original {
        assert_ne!(list, &supplied[KEY]);
        replacement_preset(&files[0], |machine| machine[KEY] = list.clone())
    } else {
        files[0].clone()
    };
    let cube = runner::repo_root().join("tests/parity/cube10.stl");
    let export = [
        "--debug",
        "0",
        "--arrange",
        "1",
        "--outputdir",
        "out",
        "--load-settings",
        &format!("{machine};{}", files[1]),
        "--load-filaments",
        &files[2],
        "--export-3mf",
        "saved.3mf",
        cube.to_str().unwrap(),
    ]
    .map(OsString::from);
    assert!(
        run(runner.bin(), root, "export", &export).status.success(),
        "{root:?}"
    );

    let mut args = vec!["--debug", "0", "--outputdir", "out", "--slice", plate];
    let settings = files[..2].join(";");
    if matches!(presets, Presets::All) {
        args.extend(["--load-settings", &settings]);
    }
    if !matches!(presets, Presets::Saved) {
        args.extend(["--load-filaments", &files[2]]);
    }
    let project = root.join("export/cwd/out/saved.3mf");
    args.push(project.to_str().unwrap());
    let argv = args.into_iter().map(OsString::from).collect::<Vec<_>>();
    let native = run(runner.bin(), root, "native", &argv);
    assert!(native.status.success(), "{native:?} {root:?}");
    let actual = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    assert_eq!(actual.status.code(), native.status.code(), "{root:?}");
    assert_eq!(actual.stderr, native.stderr, "{root:?}");
    assert_eq!(actual.stdout, native.stdout, "{root:?}");
    let expected = root.join("native/cwd");
    let observed = root.join("ares/cwd");
    assert_eq!(inventory(&observed), inventory(&expected), "{root:?}");
    let report =
        |dir: &Path| result_comparison_bytes(&fs::read(dir.join("out/result.json")).unwrap());
    let reference = report(&expected);
    let result = report(&observed);
    let native: Value = serde_json::from_slice(&reference).unwrap();
    let actual: Value = serde_json::from_slice(&result).unwrap();
    let list = original.as_ref().unwrap_or(&supplied[KEY]);
    let wanted = (!list.as_array().unwrap().is_empty()).then_some(list);
    assert_eq!(native.get(KEY), wanted, "{root:?}");
    assert_eq!(actual.get(KEY), native.get(KEY), "{root:?}");
    assert!(result == reference, "complete report differs: {root:?}");
    assert!(
        gcode(&observed) == gcode(&expected),
        "G-code differs: {root:?}"
    );
}
