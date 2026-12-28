#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Cursor, Read, Write},
};

use serde_json::{Value, json};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::helpers::{base_argv, compare_argv, fixture, temp_root, write_project};
use crate::runner::OrcaRunner;

const PROCESS_MESSAGE: &str =
    "Prime tower is partially outside the printable area, and it cannot be printed.";

fn patched_seam20() -> Vec<u8> {
    let source = fixture("seam-gap-fill-group-key/seam20.3mf");
    let mut archive = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        if name == "Metadata/project_settings.config" {
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            let mut config: Value = serde_json::from_slice(&bytes).unwrap();
            let map = config.as_object_mut().unwrap();
            map.insert("prime_tower_width".into(), json!("500"));
            map.insert("wipe_tower_x".into(), json!(["0"]));
            map.insert("wipe_tower_y".into(), json!(["0"]));
            map.insert("enable_wrapping_detection".into(), json!("1"));
            map.insert(
                "wrapping_exclude_area".into(),
                json!(["0x200", "10x200", "10x210", "0x210"]),
            );
            writer.start_file(&name, options).unwrap();
            writer
                .write_all(&serde_json::to_vec_pretty(&config).unwrap())
                .unwrap();
        } else {
            writer.raw_copy_file(entry).unwrap();
        }
    }
    writer.finish().unwrap().into_inner()
}

fn patch_settings(source: &[u8], overrides: &[(&str, Value)]) -> Vec<u8> {
    let mut archive = ZipArchive::new(Cursor::new(source)).unwrap();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let name = entry.name().to_owned();
        if name == "Metadata/project_settings.config" {
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            let mut config: Value = serde_json::from_slice(&bytes).unwrap();
            let map = config.as_object_mut().unwrap();
            for (key, value) in overrides {
                map.insert((*key).into(), value.clone());
            }
            writer.start_file(&name, options).unwrap();
            writer
                .write_all(&serde_json::to_vec_pretty(&config).unwrap())
                .unwrap();
        } else {
            writer.raw_copy_file(entry).unwrap();
        }
    }
    writer.finish().unwrap().into_inner()
}

#[test]
fn process_failure_reports_empty_warnings_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patched_seam20();
    for (label, flags) in [
        ("witness", &[][..]),
        ("strict", &["--strict"][..]),
        ("no-check", &["--no-check"][..]),
    ] {
        let root = temp_root(&format!("cli-process-warning-{label}-"));
        let input = write_project(&root, &project);
        let mut args = vec!["--outputdir", "out"];
        args.extend_from_slice(flags);
        args.extend_from_slice(&["--slice", "1", input.to_str().unwrap()]);
        let argv = base_argv(&args);
        let evidence = compare_argv(&runner, &root, &argv, &[]);
        assert_eq!(evidence.code, Some(156), "{root:?}");
        assert_eq!(evidence.report["return_code"], -100, "{root:?}");
        assert_eq!(evidence.report["warnings"], json!([]), "{root:?}");
        assert_eq!(
            String::from_utf8_lossy(&evidence.stderr).trim_end(),
            PROCESS_MESSAGE,
            "{root:?}"
        );
        assert_eq!(evidence.inventory, ["out/", "out/result.json"], "{root:?}");
    }
}

#[test]
fn export_failure_keeps_warnings_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = temp_root("cli-process-warning-export-neighbour-");
    let input = write_project(&root, &fixture("seam-gap-fill-group-key/seam20.3mf"));
    let argv = base_argv(&[
        "--outputdir",
        "out",
        "--slice",
        "1",
        "--export-3mf",
        "missing-dir/model.3mf",
        input.to_str().unwrap(),
    ]);
    let evidence = compare_argv(&runner, &root, &argv, &[]);
    assert_eq!(evidence.code, Some(243), "{root:?}");
    assert_eq!(evidence.report["return_code"], -13, "{root:?}");
    let warnings = evidence.report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{root:?}");
    assert_eq!(warnings[0]["class"], "slicing_warning_non_critical");
    assert!(
        warnings[0]["text"]
            .as_str()
            .unwrap()
            .contains("floating cantilever"),
        "{root:?}"
    );
    assert_eq!(
        evidence.inventory,
        ["out/", "out/plate_1.gcode", "out/result.json"],
        "{root:?}"
    );
    assert!(fs::metadata(root.join("ares/cwd/out/plate_1.gcode")).is_ok());
}

#[test]
fn custom_gcode_export_failure_keeps_warnings_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let project = patch_settings(
        &fixture("validation/cli-exit/custom-gcode/mk4-pause-vars.3mf"),
        &[
            ("enable_prime_tower", json!("1")),
            ("timelapse_type", json!("1")),
            ("print_sequence", json!("by layer")),
        ],
    );
    let root = temp_root("cli-process-warning-custom-gcode-");
    let input = write_project(&root, &project);
    let argv = base_argv(&[
        "--outputdir",
        "out",
        "--slice",
        "0",
        input.to_str().unwrap(),
    ]);
    let evidence = compare_argv(&runner, &root, &argv, &[]);
    assert_eq!(evidence.code, Some(156), "{root:?}");
    assert_eq!(evidence.report["return_code"], -100, "{root:?}");
    let warnings = evidence.report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{root:?}");
    assert_eq!(warnings[0]["class"], "slicing_warning_non_critical");
    assert!(
        warnings[0]["text"]
            .as_str()
            .unwrap()
            .contains("floating cantilever"),
        "{root:?}"
    );
}

#[test]
fn template_export_failure_keeps_warnings_for_by_layer_and_by_object() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    for (label, sequence) in [("by-layer", "by layer"), ("by-object", "by object")] {
        let project = patch_settings(
            &fixture("seam-gap-fill-group-key/seam20.3mf"),
            &[
                ("layer_change_gcode", json!(";{unknown_template_variable}")),
                ("print_sequence", json!(sequence)),
            ],
        );
        let root = temp_root(&format!("cli-process-warning-template-{label}-"));
        let input = write_project(&root, &project);
        let argv = base_argv(&[
            "--outputdir",
            "out",
            "--slice",
            "1",
            input.to_str().unwrap(),
        ]);
        let evidence = compare_argv(&runner, &root, &argv, &[]);
        assert_eq!(evidence.code, Some(156), "{root:?}");
        assert_eq!(evidence.report["return_code"], -100, "{root:?}");
        let warnings = evidence.report["warnings"].as_array().unwrap();
        assert_eq!(warnings.len(), 1, "{root:?}");
        assert_eq!(warnings[0]["class"], "slicing_warning_non_critical");
        assert!(
            warnings[0]["text"]
                .as_str()
                .unwrap()
                .contains("floating cantilever"),
            "{root:?}"
        );
    }
}
