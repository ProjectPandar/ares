//! Object-form slicedata load parity and representability checks.
#![cfg(target_os = "linux")]

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::{Value, json};

use crate::runner::OrcaRunner;

#[path = "cli_slicedata_layer_swap.rs"]
mod layer_swap;
#[path = "cli_slicedata_loaded_refusals.rs"]
mod refusals;
#[path = "cli_slicedata_loaded_supports.rs"]
mod supports;
#[path = "cli_slicedata_loaded_zero.rs"]
mod zero;

use super::super::cli_top_level_slice_actions::{MK4, X1C};
use super::{
    case_root, compare_result, export_cache_named, files, modified, normalized, repaired, run_bin,
    save_project,
};

fn write_cache(cwd: &Path, name: &str, payload: &Value) {
    let plate = cwd.join("cache/1");
    fs::create_dir_all(&plate).unwrap();
    fs::write(plate.join(name), serde_json::to_vec(payload).unwrap()).unwrap();
}

pub(super) fn with_settings(saved: &[u8], edits: &[(&str, &str)]) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(saved)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut file = input.by_index(index).unwrap();
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).unwrap();
        if file.name() == "Metadata/project_settings.config" {
            let mut settings: Value = serde_json::from_slice(&bytes).unwrap();
            for (key, value) in edits {
                settings[*key] = json!(value);
            }
            bytes = serde_json::to_vec(&settings).unwrap();
        }
        output
            .start_file(
                file.name(),
                zip::write::SimpleFileOptions::default().compression_method(file.compression()),
            )
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}

pub(super) fn write_case(cwd: &Path, saved: &[u8], name: &str, payload: &Value) {
    fs::create_dir_all(cwd).unwrap();
    fs::write(cwd.join("saved.3mf"), saved).unwrap();
    write_cache(cwd, name, payload);
}

pub(super) fn combined(output: &std::process::Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[test]
fn slicedata_load_object_form_matches_native_on_default_profiles() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let mut failures = Vec::new();
    for (profile, fixture) in [("mk4", MK4), ("x1c", X1C)] {
        let root = case_root(&format!("loaded-{profile}"));
        let saved = save_project(&runner, &root, fixture);
        let (name, raw) = export_cache_named(&runner, &root, &saved);
        let payload = repaired(&raw);
        let case_root = root.join("loaded");
        for side in ["native", "ares"] {
            write_case(&case_root.join(side), &saved, &name, &payload);
        }
        let args = [
            "--debug",
            "0",
            "--load-slicedata",
            "cache",
            "--slice",
            "1",
            "--outputdir",
            "out",
            "saved.3mf",
        ];
        let native = run_bin(runner.bin(), &case_root.join("native"), &args);
        let ares = run_bin(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &case_root.join("ares"),
            &args,
        );
        let mut report = Vec::new();
        if native.status.code() != Some(0) || ares.status.code() != Some(0) {
            report.push(format!(
                "rc native={:?} ares={:?}",
                native.status.code(),
                ares.status.code()
            ));
        }
        if files(&case_root.join("ares")) != files(&case_root.join("native")) {
            report.push("output inventory differs".to_owned());
        }
        let (Ok(native_bytes), Ok(ares_bytes)) = (
            fs::read(case_root.join("native/out/plate_1.gcode")),
            fs::read(case_root.join("ares/out/plate_1.gcode")),
        ) else {
            report.push("missing gcode".to_owned());
            failures.push(format!("{profile}: {}", report.join(", ")));
            continue;
        };
        if normalized(&ares_bytes, "Ares") != normalized(&native_bytes, "OrcaSlicer") {
            report.push("gcode differs from Native loaded output".to_owned());
        }
        compare_result(&mut report, &case_root);
        if !report.is_empty() {
            failures.push(format!("{profile}: {}", report.join(", ")));
        }
    }
    assert!(
        failures.is_empty(),
        "loaded object-form mismatches:\n{}",
        failures.join("\n")
    );
}

#[test]
fn slicedata_load_non_sequential_layer_ids_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("non-sequential-ids");
    let saved = save_project(&runner, &root, MK4);
    let (name, raw) = export_cache_named(&runner, &root, &saved);
    let bytes = modified(&raw, |value| {
        let layer_count = value["layers"].as_array().unwrap().len();
        assert!(17 < layer_count, "fixture must have more than 17 layers");
        value["layers"][1]["layer_id"] = Value::from(17);
    });
    let payload: Value = serde_json::from_slice(&bytes).unwrap();
    let case_root = root.join("crafted");
    for side in ["native", "ares"] {
        write_case(&case_root.join(side), &saved, &name, &payload);
    }
    let args = [
        "--debug",
        "0",
        "--load-slicedata",
        "cache",
        "--slice",
        "1",
        "--outputdir",
        "out",
        "saved.3mf",
    ];
    let native = run_bin(runner.bin(), &case_root.join("native"), &args);
    let ares = run_bin(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &case_root.join("ares"),
        &args,
    );
    assert!(
        native.status.success() && ares.status.success(),
        "non-sequential layer ids load failed: native={} ares={}",
        combined(&native),
        combined(&ares)
    );
    let native_bytes = fs::read(case_root.join("native/out/plate_1.gcode")).unwrap();
    let ares_bytes = fs::read(case_root.join("ares/out/plate_1.gcode")).unwrap();
    assert_eq!(
        normalized(&ares_bytes, "Ares"),
        normalized(&native_bytes, "OrcaSlicer")
    );
    let mut report = Vec::new();
    compare_result(&mut report, &case_root);
    assert!(
        report.is_empty(),
        "non-sequential layer id result mismatch: {report:?}"
    );
}

#[test]
fn slicedata_load_layer_count_and_height_changes_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("layer-metadata");
    let saved = save_project(&runner, &root, MK4);
    let (name, raw) = export_cache_named(&runner, &root, &saved);
    let bytes = modified(&raw, |value| {
        let layers = value["layers"].as_array_mut().unwrap();
        layers.pop();
        layers[1]["height"] = Value::from(0.25);
    });
    let payload: Value = serde_json::from_slice(&bytes).unwrap();
    let case_root = root.join("crafted");
    for side in ["native", "ares"] {
        write_case(&case_root.join(side), &saved, &name, &payload);
    }
    let args = [
        "--debug",
        "0",
        "--load-slicedata",
        "cache",
        "--slice",
        "1",
        "--outputdir",
        "out",
        "saved.3mf",
    ];
    let native = run_bin(runner.bin(), &case_root.join("native"), &args);
    let ares = run_bin(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &case_root.join("ares"),
        &args,
    );
    assert!(
        native.status.success() && ares.status.success(),
        "layer metadata load failed: native={} ares={}",
        combined(&native),
        combined(&ares)
    );
    let native_bytes = fs::read(case_root.join("native/out/plate_1.gcode")).unwrap();
    let ares_bytes = fs::read(case_root.join("ares/out/plate_1.gcode")).unwrap();
    assert_eq!(
        normalized(&ares_bytes, "Ares"),
        normalized(&native_bytes, "OrcaSlicer")
    );
    let mut report = Vec::new();
    compare_result(&mut report, &case_root);
    assert!(
        report.is_empty(),
        "layer metadata result mismatch: {report:?}"
    );
}

#[test]
fn slicedata_load_multi_object_plate_fails_loudly() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("multi-object");
    let saved = save_project(&runner, &root, "tests/parity/arachne/default-prisms.3mf");
    let (name, raw) = export_cache_named(&runner, &root, &saved);
    let payload = repaired(&raw);
    let cwd = root.join("ares");
    write_case(&cwd, &saved, &name, &payload);
    let args = [
        "--debug",
        "0",
        "--load-slicedata",
        "cache",
        "--slice",
        "1",
        "--outputdir",
        "out",
        "saved.3mf",
    ];
    let ares = run_bin(Path::new(env!("CARGO_BIN_EXE_ares")), &cwd, &args);
    let output = combined(&ares);
    assert!(
        !ares.status.success(),
        "Ares unexpectedly loaded a multi-object plate: {output}"
    );
    assert!(
        !cwd.join("out/plate_1.gcode").exists(),
        "Ares wrote G-code for multi-object plate"
    );
    assert!(
        output.contains("multi-object") && output.contains("Print.cpp:6930-6953"),
        "multi-object error lacks field/citation: {output}"
    );
}

#[test]
fn slicedata_load_multi_volume_first_layer_groups_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let mut failures = Vec::new();
    for (label, fixture) in [
        (
            "groups-separated",
            "tests/parity/auto-brim-exact-group-assignment/separated-auto.3mf",
        ),
        (
            "groups-overlap",
            "tests/parity/auto-brim-exact-group-assignment/overlap-auto.3mf",
        ),
    ] {
        let root = case_root(label);
        let saved = save_project(&runner, &root, fixture);
        let (name, raw) = export_cache_named(&runner, &root, &saved);
        let payload = repaired(&raw);
        let case_root = root.join("loaded");
        for side in ["native", "ares"] {
            write_case(&case_root.join(side), &saved, &name, &payload);
        }
        let args = [
            "--debug",
            "0",
            "--load-slicedata",
            "cache",
            "--slice",
            "1",
            "--outputdir",
            "out",
            "saved.3mf",
        ];
        let native = run_bin(runner.bin(), &case_root.join("native"), &args);
        let ares = run_bin(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &case_root.join("ares"),
            &args,
        );
        let mut report = Vec::new();
        if native.status.code() != Some(0) || ares.status.code() != Some(0) {
            report.push(format!(
                "rc native={:?} ares={:?}: native={} ares={}",
                native.status.code(),
                ares.status.code(),
                combined(&native),
                combined(&ares)
            ));
        }
        if files(&case_root.join("ares")) != files(&case_root.join("native")) {
            report.push("output inventory differs".to_owned());
        }
        let (Ok(native_bytes), Ok(ares_bytes)) = (
            fs::read(case_root.join("native/out/plate_1.gcode")),
            fs::read(case_root.join("ares/out/plate_1.gcode")),
        ) else {
            report.push("missing gcode".to_owned());
            failures.push(format!("{label}: {}", report.join(", ")));
            continue;
        };
        if normalized(&ares_bytes, "Ares") != normalized(&native_bytes, "OrcaSlicer") {
            report.push("gcode differs from Native loaded output".to_owned());
        }
        compare_result(&mut report, &case_root);
        if !report.is_empty() {
            failures.push(format!("{label}: {}", report.join(", ")));
        }
    }
    assert!(
        failures.is_empty(),
        "loaded multi-volume first-layer group mismatches:\n{}",
        failures.join("\n")
    );
}
