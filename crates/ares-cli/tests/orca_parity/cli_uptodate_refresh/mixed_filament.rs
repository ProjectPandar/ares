use std::{ffi::OsString, fs, path::Path};

use super::{artifact_dir, project, values};
use crate::{
    case_support::cli_no_check::{inventory, run},
    golden::compare_ordered_bytes_generator_only,
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

const REPLACE: &[&str] = &["--load-filaments", "filament.json"];
const REFRESH: &[&str] = &["--uptodate", "--uptodate-settings", "process.json"];

#[test]
fn machine_replacement_keeps_process_refresh_on_selected_plate() {
    verify_settings("1", true, "process.json", ["46", "8", "1.25"]);
}

#[test]
fn machine_replacement_keeps_process_refresh_on_all_plates() {
    verify_settings("0", true, "machine.json;process.json", ["46", "8", "1.25"]);
}

#[test]
fn process_replacement_keeps_machine_refresh_on_selected_plate() {
    verify_settings("1", false, "machine.json", ["45", "9", "1.25"]);
}

#[test]
fn process_replacement_keeps_machine_refresh_on_all_plates() {
    verify_settings("0", false, "machine.json;process.json", ["45", "9", "1.25"]);
}

#[test]
fn filament_replacement_and_refresh_on_selected_plate() {
    verify("1", &[REPLACE, REFRESH].concat(), ["40", "8", "1.35"]);
}

#[test]
fn filament_replacement_and_refresh_on_all_plates() {
    verify("0", &[REPLACE, REFRESH].concat(), ["40", "8", "1.35"]);
}

#[test]
fn omission_and_independent_preset_controls_on_selected_plate() {
    verify_controls("1");
}

#[test]
fn omission_and_independent_preset_controls_on_all_plates() {
    verify_controls("0");
}

fn verify_controls(selection: &str) {
    verify(selection, &[], ["44", "6", "1.25"]);
    verify(selection, REPLACE, ["44", "6", "1.35"]);
    verify(
        selection,
        &[REPLACE, &REFRESH[1..]].concat(),
        ["44", "6", "1.35"],
    );
    verify(selection, REFRESH, ["40", "8", "1.25"]);
}

fn verify(selection: &str, flags: &[&str], expected: [&str; 3]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir();
    project(&root);
    compare(&runner, &root, selection, flags, expected);
}

fn verify_settings(selection: &str, replace_machine: bool, refresh: &str, expected: [&str; 3]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifact_dir();
    project(&root);
    let (file, key, value) = if replace_machine {
        ("machine.json", "extruder_clearance_dist_to_rod", "46")
    } else {
        ("process.json", "bottom_color_penetration_layers", "9")
    };
    let mut replacement = super::gcodes_support::read_json(&root, file);
    replacement[key] = value.into();
    fs::write(root.join("replacement.json"), replacement.to_string()).unwrap();
    compare(
        &runner,
        &root,
        selection,
        &[
            "--load-settings",
            "replacement.json",
            "--uptodate",
            "--uptodate-settings",
            refresh,
        ],
        expected,
    );
}

fn compare(runner: &OrcaRunner, root: &Path, selection: &str, flags: &[&str], expected: [&str; 3]) {
    let argv = [
        "--debug",
        "0",
        "--slice",
        selection,
        "--outputdir",
        "out",
        "--arrange",
        "0",
    ]
    .into_iter()
    .chain(flags.iter().copied())
    .chain(["retained.3mf"])
    .map(|arg| {
        if arg.ends_with(".json") || arg.ends_with(".3mf") {
            arg.split(';')
                .map(|file| root.join(file).into_os_string())
                .collect::<Vec<_>>()
                .join(std::ffi::OsStr::new(";"))
        } else {
            OsString::from(arg)
        }
    })
    .collect::<Vec<_>>();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();
    let native = run(runner.bin(), root, "native", &argv);
    assert_eq!(native.status.code(), Some(0), "Native: {root:?}");
    let native_out = root.join("native/cwd/out");
    let native_gcode = fs::read(native_out.join("plate_1.gcode")).unwrap();
    values(&native_gcode, expected);

    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), root, "ares", &argv);
    assert_eq!(ares.status.code(), native.status.code(), "Ares: {root:?}");
    let ares_out = root.join("ares/cwd/out");
    for out in [&native_out, &ares_out] {
        assert_eq!(inventory(out), ["plate_1.gcode", "result.json"], "{out:?}");
    }
    let report = |out: &Path| result_comparison_bytes(&fs::read(out.join("result.json")).unwrap());
    assert_eq!(report(&native_out), report(&ares_out), "{root:?}");
    let ares_gcode = fs::read(ares_out.join("plate_1.gcode")).unwrap();
    compare_ordered_bytes_generator_only(&native_gcode, &ares_gcode)
        .unwrap_or_else(|error| panic!("{root:?}: {error}"));
}
