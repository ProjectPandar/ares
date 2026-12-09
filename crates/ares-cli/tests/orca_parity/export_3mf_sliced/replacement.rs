use std::{fs, path::Path};

use serde_json::{Value, json};

use super::super::export_3mf_sliced_rejection::rewrite_project;
use super::{
    GCODE, compare_sliced_archives, invoke, read_members,
    uptodate::{installed_ares, report},
    write_saved_input,
};
use crate::OrcaRunner;

const ARCHIVE: &str = "exported.3mf";
const SETTINGS: &str = "Metadata/project_settings.config";
const ROD: &str = "extruder_clearance_dist_to_rod";
const LOAD: &[&str] = &["--load-settings", "machine-replacement.json"];
const PROCESS: &[&str] = &["--uptodate-settings", "process-refresh.json"];

#[test]
fn omission_keeps_saved_machine() {
    run(&[], false, ("33", 2, ""));
}

#[test]
fn process_refresh_without_replacement() {
    run(&[&["--uptodate"], PROCESS].concat(), false, ("33", 3, ""));
}

#[test]
fn omission_preserves_machine_dirty_column() {
    run(&[], true, ("33", 2, ROD));
}

#[test]
fn machine_replacement_reaches_sliced_archive() {
    run(LOAD, false, ("46", 2, ""));
}

#[test]
fn machine_replacement_with_inactive_process_list() {
    run(&[LOAD, PROCESS].concat(), false, ("46", 2, ""));
}

#[test]
fn machine_replacement_with_retained_process_refresh() {
    run(
        &[LOAD, &["--uptodate"], PROCESS].concat(),
        false,
        ("46", 3, ""),
    );
}

#[test]
fn machine_replacement_takes_precedence_over_machine_refresh() {
    let both = &[
        "--uptodate",
        "--uptodate-settings",
        "machine-refresh.json;process-refresh.json",
    ];
    run(&[LOAD, both].concat(), false, ("46", 3, ""));
}

#[test]
fn machine_replacement_clears_saved_machine_dirty_column() {
    run(LOAD, true, ("46", 2, ""));
}

fn run(flags: &[&str], authored: bool, expected: (&str, u32, &str)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let source = root.join("source/cwd");
    fs::create_dir_all(&source).unwrap();
    write_saved_input(&runner, &source);
    let mut machine: Value =
        serde_json::from_slice(&fs::read(source.join("machine.json")).unwrap()).unwrap();
    assert_eq!(machine[ROD], "33");
    machine[ROD] = json!("46");
    let replacement = serde_json::to_vec(&machine).unwrap();
    machine[ROD] = json!("45");
    let refresh = serde_json::to_vec(&machine).unwrap();
    let mut process: Value =
        serde_json::from_slice(&fs::read(source.join("process.json")).unwrap()).unwrap();
    assert_eq!(process["wall_loops"], "2");
    process["wall_loops"] = json!("3");
    let process = serde_json::to_vec(&process).unwrap();
    let mut saved = fs::read(source.join("saved.3mf")).unwrap();
    if authored {
        saved = rewrite_project(&saved, |name, text| {
            if name != SETTINGS {
                return text.to_owned();
            }
            let mut settings: Value = serde_json::from_str(text).unwrap();
            assert_eq!(
                settings["different_settings_to_system"],
                json!(["", "", ""])
            );
            settings["different_settings_to_system"][2] = json!(ROD);
            settings.to_string()
        });
    }
    let native = root.join("native/cwd");
    let ares = root.join("ares/cwd");
    for cwd in [&native, &ares] {
        fs::create_dir_all(cwd).unwrap();
        fs::write(cwd.join("saved.3mf"), &saved).unwrap();
        fs::write(cwd.join("machine-replacement.json"), &replacement).unwrap();
        fs::write(cwd.join("machine-refresh.json"), &refresh).unwrap();
        fs::write(cwd.join("process-refresh.json"), &process).unwrap();
    }
    let argv = [
        ["--debug", "0", "--slice", "1", "--export-3mf", ARCHIVE].as_slice(),
        flags,
        &["saved.3mf"],
    ]
    .concat();
    assert_eq!(
        invoke(runner.bin(), &native, &argv),
        Some(0),
        "Native exit in {native:?}"
    );
    assert_output(&native, expected);
    assert_eq!(
        invoke(&installed_ares(root), &ares, &argv),
        Some(0),
        "Ares exit in {ares:?}"
    );
    assert_output(&ares, expected);
    assert_eq!(report(&native), report(&ares), "{root:?}");
    compare_sliced_archives(&native.join(ARCHIVE), &ares.join(ARCHIVE));
}

fn assert_output(cwd: &Path, (rod, walls, machine_dirty): (&str, u32, &str)) {
    let members = read_members(&cwd.join(ARCHIVE));
    let member = |name| {
        &members
            .iter()
            .find(|entry| entry.name == name)
            .unwrap()
            .bytes
    };
    let settings: Value = serde_json::from_slice(member(SETTINGS)).unwrap();
    assert_eq!(settings[ROD], rod, "{cwd:?}");
    assert_eq!(settings["wall_loops"], walls.to_string(), "{cwd:?}");
    assert_eq!(
        settings["different_settings_to_system"],
        json!(["", "", machine_dirty]),
        "{cwd:?}"
    );
    assert_eq!(settings["inherits_group"], json!(["", "", ""]), "{cwd:?}");
    let gcode = std::str::from_utf8(member(GCODE)).unwrap();
    for line in [
        format!("; {ROD} = {rod}"),
        format!("; wall_loops = {walls}"),
    ] {
        assert!(
            gcode.lines().any(|actual| actual == line),
            "missing {line:?} in {cwd:?}"
        );
    }
    let result: Value = serde_json::from_slice(&report(cwd)).unwrap();
    assert_eq!(result["wall_loops"], walls, "{cwd:?}");
}
