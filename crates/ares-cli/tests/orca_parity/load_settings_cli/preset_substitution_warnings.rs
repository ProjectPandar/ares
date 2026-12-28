//! Native comparison for `config_value_substituted` warnings in `result.json`
//! (`OrcaSlicer.cpp:513-533,535-586,1992,2205-2267`; `Config.cpp:645-712,1022-1071`).

use std::{
    ffi::OsString,
    fs,
    io::{Cursor, Write},
    path::Path,
};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::banner_normalized;
use crate::{
    artifacts,
    case_support::cli_run as run,
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const STL_DIR: &str = "tests/parity/direct-stl-process-compatibility";
const SAVED_PROJECT: &str = "tests/parity/validation/load-settings-3mf/compatible-input.3mf";
const PROJECT_SETTINGS: &str = "Metadata/project_settings.config";

#[derive(Default, Clone)]
struct Edits {
    machine: Vec<(&'static str, Value)>,
    process: Vec<(&'static str, Value)>,
    filament: Vec<(&'static str, Value)>,
    project: Vec<(&'static str, Value)>,
}

#[test]
fn process_preset_invalid_enum_matches_native_result_json() {
    let edits = Edits {
        process: vec![("support_ironing_pattern", json!("bogus_pattern"))],
        ..Default::default()
    };
    compare_stl(
        "process-single",
        &edits,
        &["--slice", "0", "--outputdir", "out"],
        1,
        true,
    );
}

#[test]
fn filament_preset_invalid_enum_matches_native_result_json() {
    let edits = Edits {
        filament: vec![("filament_z_hop_types", json!(["bogus_hop"]))],
        ..Default::default()
    };
    compare_stl(
        "filament-single",
        &edits,
        &["--slice", "0", "--outputdir", "out"],
        1,
        true,
    );
}

#[test]
fn machine_preset_invalid_enum_matches_native_result_json() {
    let edits = Edits {
        machine: vec![("thumbnails_format", json!("BOGUS_FMT"))],
        ..Default::default()
    };
    compare_stl(
        "machine-single",
        &edits,
        &["--slice", "0", "--outputdir", "out"],
        1,
        true,
    );
}

#[test]
fn several_preset_substitutions_across_all_kinds_match_native_result_json() {
    let edits = multi_preset_edits();
    for (label, action) in [
        (
            "multi-slice0-strict",
            &["--strict", "--slice", "0", "--outputdir", "out"][..],
        ),
        ("multi-slice1", &["--slice", "1", "--outputdir", "out"][..]),
    ] {
        compare_stl(label, &edits, action, 6, true);
    }
}

#[test]
fn scalar_enum_array_in_preset_matches_native_result_json() {
    let edits = Edits {
        process: vec![("seam_position", json!(["bogus_arr"]))],
        ..Default::default()
    };
    compare_stl(
        "scalar-enum-array",
        &edits,
        &["--slice", "0", "--outputdir", "out"],
        1,
        true,
    );
}

#[test]
fn stl_export_settings_info_and_export_stl_match_native_result_json() {
    let edits = multi_preset_edits();
    for (label, action) in [
        (
            "stl-export-settings",
            &[
                "--export-settings",
                "out/settings.json",
                "--outputdir",
                "out",
            ][..],
        ),
        ("stl-info", &["--info", "--outputdir", "out"][..]),
        (
            "stl-export-stl",
            &["--export-stl", "--outputdir", "out"][..],
        ),
    ] {
        compare_stl(label, &edits, action, 6, false);
    }
}

#[test]
fn saved_project_invalid_enums_and_loaded_presets_match_native_result_json() {
    let saved_only = Edits {
        project: vec![
            ("support_ironing_pattern", json!("bogus_proj")),
            ("thumbnails_format", json!("BOGUS_PROJ_FMT")),
            ("filament_z_hop_types", json!(["bogus_proj_hop"])),
        ],
        ..Default::default()
    };
    for (label, action, gcode) in [
        (
            "saved-only-slice1",
            &["--slice", "1", "--outputdir", "out"][..],
            true,
        ),
        (
            "saved-only-info",
            &["--info", "--outputdir", "out"][..],
            false,
        ),
        (
            "saved-only-export-stl",
            &["--export-stl", "--outputdir", "out"][..],
            false,
        ),
    ] {
        compare_saved(label, &saved_only, false, action, (3, gcode));
    }
    let mut combined = multi_preset_edits();
    combined.project = saved_only.project;
    for (label, action) in [
        (
            "saved-and-presets-slice0",
            &["--slice", "0", "--outputdir", "out"][..],
        ),
        (
            "saved-and-presets-export-3mf-sliced",
            &[
                "--slice",
                "1",
                "--export-3mf",
                "sliced.3mf",
                "--outputdir",
                "out",
            ][..],
        ),
        (
            "saved-and-presets-slice1-export-settings",
            &[
                "--slice",
                "1",
                "--export-settings",
                "out/settings.json",
                "--outputdir",
                "out",
            ][..],
        ),
    ] {
        compare_saved(label, &combined, true, action, (9, true));
    }
}

fn multi_preset_edits() -> Edits {
    Edits {
        machine: vec![
            ("z_hop_types", json!(["bogus_z"])),
            ("thumbnails_format", json!("BOGUS_FMT")),
        ],
        process: vec![
            ("wall_generator", json!("bogus_wall")),
            ("seam_position", json!("bogus_seam")),
        ],
        filament: vec![
            ("filament_z_hop_types", json!(["Normal Lift", "bogus_hop"])),
            ("overhang_fan_threshold", json!(["bogus_ov"])),
        ],
        project: Vec::new(),
    }
}

fn compare_stl(
    label: &str,
    edits: &Edits,
    action: &[&str],
    expected_warnings: usize,
    check_gcode: bool,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("preset-subst-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let stl = repo_root().join(STL_DIR).join("cube10.stl");
    let mut argv: Vec<OsString> = vec![
        "--load-settings".into(),
        "machine.json;process.json".into(),
        "--load-filaments".into(),
        "filament.json".into(),
    ];
    argv.extend(action.iter().map(OsString::from));
    argv.push(stl.into_os_string());
    run_and_compare(
        (&runner, &root, label),
        &argv,
        (expected_warnings, check_gcode),
        |cwd| {
            write_presets(cwd, edits);
        },
    );
}

fn compare_saved(
    label: &str,
    edits: &Edits,
    load_presets: bool,
    action: &[&str],
    expectation: (usize, bool),
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("preset-subst-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let project = edited_saved_project(&edits.project);
    let mut argv: Vec<OsString> = Vec::new();
    if load_presets {
        argv.extend([
            "--load-settings".into(),
            "machine.json;process.json".into(),
            "--load-filaments".into(),
            "filament.json".into(),
        ]);
    }
    argv.extend(action.iter().map(OsString::from));
    argv.push("project.3mf".into());
    run_and_compare((&runner, &root, label), &argv, expectation, |cwd| {
        if load_presets {
            write_presets(cwd, edits);
        }
        fs::write(cwd.join("project.3mf"), &project).unwrap();
    });
}

fn run_and_compare(
    (runner, root, label): (&OrcaRunner, &Path, &str),
    argv: &[OsString],
    (expected_warnings, check_gcode): (usize, bool),
    prepare_cwd: impl Fn(&Path),
) {
    fs::write(root.join("argv.json"), serde_json::to_vec(argv).unwrap()).unwrap();
    let mut outputs = Vec::new();
    for (engine, bin) in [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        let cwd = root.join("cwd");
        fs::create_dir_all(cwd.join("out")).unwrap();
        prepare_cwd(&cwd);
        outputs.push(run(bin, root, engine, argv));
    }
    let [native, ares] = outputs.try_into().unwrap();
    assert_eq!(native.status.code(), Some(0), "{label}: native {root:?}");
    assert_eq!(
        ares.status.code(),
        native.status.code(),
        "{label}: exit code differs in {root:?}; ares stderr: {}",
        String::from_utf8_lossy(&ares.stderr),
    );
    assert_eq!(
        String::from_utf8_lossy(&ares.stderr),
        String::from_utf8_lossy(&native.stderr),
        "{label}: stderr differs in {root:?}"
    );
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    let parsed: Value = serde_json::from_slice(&native_report).unwrap();
    let warnings = parsed["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), expected_warnings, "{label}: {warnings:?}");
    assert!(
        warnings
            .iter()
            .all(|entry| entry["class"] == "config_value_substituted"),
        "{label}: {warnings:?}"
    );
    assert_eq!(
        String::from_utf8(result_comparison_bytes(&ares_report)).unwrap(),
        String::from_utf8(result_comparison_bytes(&native_report)).unwrap(),
        "{label}: complete result.json differs in {root:?}"
    );
    if check_gcode {
        let native_gcode = fs::read(native_cwd.join("out/plate_1.gcode")).unwrap();
        let ares_gcode = fs::read(ares_cwd.join("out/plate_1.gcode")).unwrap();
        assert_eq!(
            banner_normalized(&ares_gcode),
            banner_normalized(&native_gcode),
            "{label}: G-code differs in {root:?}"
        );
    }
}

fn write_presets(cwd: &Path, edits: &Edits) {
    let source = repo_root().join(STL_DIR);
    for (name, patch) in [
        ("machine.json", &edits.machine),
        ("process.json", &edits.process),
        ("filament.json", &edits.filament),
    ] {
        let mut object: Value =
            serde_json::from_slice(&fs::read(source.join(name)).unwrap()).unwrap();
        let map = object.as_object_mut().unwrap();
        for (key, value) in patch {
            map.insert((*key).to_owned(), value.clone());
        }
        fs::write(cwd.join(name), serde_json::to_vec_pretty(&object).unwrap()).unwrap();
    }
}

fn edited_saved_project(patch: &[(&'static str, Value)]) -> Vec<u8> {
    let input = fs::read(repo_root().join(SAVED_PROJECT)).unwrap();
    let mut archive = ZipArchive::new(Cursor::new(input)).unwrap();
    let mut output = ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let name = member.name().to_owned();
        if name == PROJECT_SETTINGS {
            let mut config: Value = serde_json::from_reader(&mut member).unwrap();
            let map = config.as_object_mut().unwrap();
            for (key, value) in patch {
                map.insert((*key).to_owned(), value.clone());
            }
            output
                .start_file(name, SimpleFileOptions::default())
                .unwrap();
            output
                .write_all(&serde_json::to_vec_pretty(&config).unwrap())
                .unwrap();
        } else {
            output.raw_copy_file(member).unwrap();
        }
    }
    output.finish().unwrap().into_inner()
}
