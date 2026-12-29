//! Shared extruder printable-area recentering
//! (`OrcaSlicer.cpp:4383-4413,4659-4666`).

use std::{ffi::OsString, fs, path::Path};

use serde_json::{Value, json};

use super::super::{
    cli_no_check::{inventory, run},
    export_3mf_sliced_rejection::rewrite_project,
};
use super::{compare, outputs};
use crate::{
    load_settings_cli::preset_files,
    runner::{OrcaRunner, repo_root},
};

const SOURCE: &str = "tests/parity/nozzle-id-diameters/h2d-canonical-startup.3mf";
const EXCLUDE: &str = "--bed-exclude-area";
const AREA: &str = "--printable-area";
const HEIGHT: &str = "--printable-height";
const CORNER: &str = "0x0,27x0,27x42,0x42";
const SMALLER: &str = "0x0,375x0,375x315,0x315";
const LARGER: &str = "0x0,375x0,375x330,0x330";
const PLATES: &[&str] = &["plate_1.gcode"];

#[test]
fn exclusion_recenters_shared_extruder_bed() {
    verify_direct(&[EXCLUDE, CORNER], &[]);
}

#[test]
fn smaller_area_recenters_shared_extruder_bed() {
    verify_direct(&[AREA, SMALLER], &[]);
}

#[test]
fn reduced_height_recenters_shared_extruder_bed() {
    verify_direct(&[HEIGHT, "200"], &[]);
}

#[test]
fn height_count_mismatch_uses_exclusion_center() {
    verify_direct(
        &[EXCLUDE, CORNER],
        &[("extruder_printable_height", json!(["320"]))],
    );
}

#[test]
fn asymmetric_extruder_areas_use_intersection_center() {
    verify_direct(
        &[EXCLUDE, CORNER],
        &[
            (
                "extruder_printable_area",
                json!(["0x0,325x0,325x320,0x320", "50x0,350x0,350x320,50x320"]),
            ),
            ("extruder_printable_height", json!(["320", "325"])),
        ],
    );
}

#[test]
fn growth_keeps_bed_center() {
    verify_direct(&[AREA, LARGER], &[]);
}

#[test]
fn empty_extruder_areas_use_exclusion_center() {
    verify_direct(
        &[EXCLUDE, CORNER],
        &[("extruder_printable_area", json!([]))],
    );
}

#[test]
fn loaded_preset_exclusion_recenters_shared_extruder_bed() {
    verify_loaded(&[EXCLUDE, CORNER]);
}

#[test]
fn loaded_preset_smaller_area_recenters_shared_extruder_bed() {
    verify_loaded(&[AREA, SMALLER]);
}

#[test]
fn loaded_preset_growth_recenters_shared_extruder_bed() {
    verify_loaded(&[AREA, LARGER]);
}

fn verify_direct(options: &[&str], edits: &[(&str, Value)]) {
    verify(options, edits, false);
}

fn verify_loaded(options: &[&str]) {
    verify(options, &[], true);
}

fn verify(options: &[&str], edits: &[(&str, Value)], loaded: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir().join("h2d-shared-recenter");
    let saved = root.join("saved.3mf");
    let export = [
        OsString::from("--export-3mf"),
        saved.clone().into_os_string(),
        repo_root().join(SOURCE).into_os_string(),
    ];
    let result = run(runner.bin(), &root, "resave", &export);
    assert!(result.status.success(), "{root:?}: {result:?}");
    let input = if edits.is_empty() {
        saved
    } else {
        let bytes = rewrite_project(&fs::read(&saved).unwrap(), |name, text| {
            if name != "Metadata/project_settings.config" {
                return text.to_owned();
            }
            let mut config: Value = serde_json::from_str(text).unwrap();
            for (key, value) in edits {
                config[*key] = value.clone();
            }
            config.to_string()
        });
        let path = root.join("edited.3mf");
        fs::write(&path, bytes).unwrap();
        path
    };
    let mut argv: Vec<OsString> = ["--slice", "1", "--outputdir", "out"]
        .into_iter()
        .map(OsString::from)
        .collect();
    if loaded {
        let presets_dir = root.join("presets");
        fs::create_dir_all(&presets_dir).unwrap();
        let presets = preset_files(&presets_dir, "BBL", "Bambu Lab H2D 0.4 nozzle");
        argv.extend([
            OsString::from("--load-settings"),
            OsString::from(format!("{};{}", presets[0], presets[1])),
            OsString::from("--load-filaments"),
            OsString::from(presets[2..].join(";")),
        ]);
    }
    argv.extend(options.iter().map(OsString::from));
    argv.push(input.into_os_string());
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert!(native.status.success(), "{root:?}: {native:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    let expected = root.join("native/cwd");
    let actual = root.join("ares/cwd");
    let files = inventory(&expected);
    assert_eq!(inventory(&actual), files, "{root:?}");
    for path in files.iter().filter(|name| name.ends_with(".log")) {
        assert_eq!(
            fs::read_to_string(actual.join(path)).unwrap(),
            fs::read_to_string(expected.join(path)).unwrap(),
            "{path} in {root:?}"
        );
    }
    compare(
        &outputs(&expected, true, PLATES),
        &outputs(&actual, true, PLATES),
        false,
        &root,
    );
}
