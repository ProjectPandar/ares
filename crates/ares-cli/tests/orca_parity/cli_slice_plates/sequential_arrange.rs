use std::{ffi::OsString, fs, path::Path};

use super::super::cli_no_check::{inventory, run};
use super::{compare, outputs};
use crate::runner::{OrcaRunner, repo_root};

const BY_OBJECT: &str = "tests/parity/filament-group-sequential/by-object.3mf";
const TWO_OBJECTS: &str =
    ".generated-fixtures/tests/parity/validation/seam-two-nearest-control.3mf";
const ROD: &str = "--extruder-clearance-height-to-rod";

#[test]
fn selected_plate_rearranges_by_object() {
    verify(BY_OBJECT, &[], "1", &[]);
}

#[test]
fn selected_plate_rearranges_with_incoming_tool() {
    verify(
        "tests/parity/filament-group-sequential/incoming-tool.3mf",
        &[],
        "1",
        &[],
    );
}

#[test]
fn selected_plate_rearranges_with_shared_tool() {
    verify(
        "tests/parity/filament-group-sequential/shared-tool.3mf",
        &[],
        "1",
        &[],
    );
}

#[test]
fn by_layer_keeps_the_saved_positions() {
    verify(
        "tests/parity/filament-group-sequential/by-layer.3mf",
        &[],
        "1",
        &[],
    );
}

#[test]
fn all_plates_keep_the_saved_positions() {
    verify(BY_OBJECT, &[], "0", &[]);
}

#[test]
fn clearance_check_follows_explicit_disable() {
    verify(BY_OBJECT, &[], "1", &["--arrange", "0"]);
}

#[test]
fn explicit_force_rearranges_the_selected_plate() {
    verify(BY_OBJECT, &[], "1", &["--arrange", "1"]);
}

#[test]
fn exact_rod_height_keeps_the_saved_positions() {
    verify(
        TWO_OBJECTS,
        &["--print-sequence", "by object", ROD, "47.5"],
        "1",
        &[],
    );
}

#[test]
fn rounded_rod_height_triggers_arrangement() {
    verify(
        TWO_OBJECTS,
        &["--print-sequence", "by object", ROD, "47.4"],
        "1",
        &[],
    );
}

#[test]
fn compare_the_saved_height_before_applying_the_override() {
    verify(
        TWO_OBJECTS,
        &["--print-sequence", "by object", ROD, "47.4"],
        "1",
        &[ROD, "47.5"],
    );
}

#[test]
fn rounded_lid_height_triggers_arrangement() {
    verify(
        TWO_OBJECTS,
        &[
            "--print-sequence",
            "by object",
            "--extruder-clearance-height-to-lid",
            "25.4",
        ],
        "1",
        &[],
    );
}

#[test]
fn rounded_radius_triggers_arrangement() {
    verify(
        TWO_OBJECTS,
        &[
            "--print-sequence",
            "by object",
            "--extruder-clearance-radius",
            "47.4",
        ],
        "1",
        &[],
    );
}

fn verify(source: &str, save: &[&str], selection: &str, options: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("sequential-arrange");
    let saved = root.join("saved.3mf");
    let mut export: Vec<_> = save.iter().map(OsString::from).collect();
    export.extend([
        "--export-3mf".into(),
        saved.clone().into_os_string(),
        repo_root().join(source).into_os_string(),
    ]);
    let result = run(runner.bin(), &root, "resave", &export);
    assert!(result.status.success(), "{root:?}: {result:?}");

    let mut argv: Vec<_> = ["--slice", selection, "--outputdir", "out"]
        .into_iter()
        .chain(options.iter().copied())
        .map(OsString::from)
        .collect();
    argv.push(saved.into_os_string());
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let slice = |bin: &Path, name: &str| {
        let result = run(bin, &root, name, &argv);
        let work = root.join(name).join("cwd");
        assert!(result.status.success(), "{work:?}: {result:?}");
        assert_eq!(
            inventory(&work.join("out")),
            ["plate_1.gcode", "result.json"]
        );
        outputs(&work, true, &["plate_1.gcode"])
    };
    let expected = slice(runner.bin(), "native");
    let actual = slice(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    compare(&expected, &actual, false, &root);
}
