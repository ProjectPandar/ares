use std::{
    fs,
    io::{Cursor, Read, Write},
    path::Path,
};

use serde_json::{Value, json};

use crate::runner::OrcaRunner;

use super::super::super::cli_top_level_slice_actions::MK4;
use super::super::{
    case_root, compare_result, export_cache_named, files, modified, normalized, repaired, run_bin,
    save_project,
};
use super::{combined, write_case};

fn set_no_extrusion(value: &mut Value) -> bool {
    match value {
        Value::Object(map) => {
            if matches!(
                map.get("entity_type").and_then(Value::as_str),
                Some("path" | "multipath" | "loop")
            ) && let Some(Value::Array(paths)) = map.get_mut("paths")
                && let Some(Value::Object(path)) = paths.get_mut(0)
            {
                path.insert("no_extrusion".to_owned(), Value::Bool(true));
                return true;
            }
            for child in map.values_mut() {
                if set_no_extrusion(child) {
                    return true;
                }
            }
            false
        }
        Value::Array(items) => {
            for child in items {
                if set_no_extrusion(child) {
                    return true;
                }
            }
            false
        }
        _ => false,
    }
}

fn with_settings(saved: &[u8], edits: &[(&str, &str)]) -> Vec<u8> {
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

fn assert_loud_failure(
    root: &Path,
    name: &str,
    saved: &[u8],
    payload: &Value,
    (field, citation): (&str, &str),
) {
    let cwd = root.join("ares");
    write_case(&cwd, saved, name, payload);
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
        "Ares unexpectedly succeeded for {field}: {output}"
    );
    assert!(
        !cwd.join("out/plate_1.gcode").exists(),
        "Ares wrote G-code for {field}"
    );
    assert!(
        output.contains(field) && output.contains(citation),
        "error for {field} lacks field/citation: {output}"
    );
}

#[test]
fn slicedata_load_unrepresentable_fields_fail_loudly() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("loud");
    let saved = save_project(&runner, &root, MK4);
    let (name, raw) = export_cache_named(&runner, &root, &saved);
    let surface = modified(&raw, |value| {
        value["layers"][0]["layer_regions"][0]["slices"][0]["surface_type"] = Value::from(3);
    });
    let surface: Value = serde_json::from_slice(&surface).unwrap();
    assert_loud_failure(
        &root.join("surface"),
        &name,
        &saved,
        &surface,
        ("surface_type", "Surface.hpp:16"),
    );
    let no_extrusion = modified(&raw, |value| {
        assert!(
            set_no_extrusion(value),
            "payload has at least one extrusion path"
        );
    });
    let no_extrusion: Value = serde_json::from_slice(&no_extrusion).unwrap();
    assert_loud_failure(
        &root.join("no-extrusion"),
        &name,
        &saved,
        &no_extrusion,
        ("no_extrusion", "Print.cpp:6353"),
    );
}

#[test]
fn slicedata_load_crafted_payloads_fail_loudly() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("crafted");
    let saved = save_project(&runner, &root, MK4);
    let (name, raw) = export_cache_named(&runner, &root, &saved);
    let empty_perimeters = json!({
        "no_sort": false,
        "entity_type": "collection",
        "entities": [{"no_sort": false, "entity_type": "collection", "entities": []}]
    });
    let empty_fills = json!({
        "no_sort": false,
        "entity_type": "collection",
        "entities": [{"no_sort": false, "entity_type": "collection", "entities": []}]
    });
    let empty_polyline = json!({
        "no_sort": false,
        "entity_type": "collection",
        "entities": [{
            "no_sort": false,
            "entity_type": "collection",
            "entities": [{
                "entity_type": "path",
                "paths": [{
                    "polyline": {"points": [], "arc_fitting": []},
                    "mm3_per_mm": 0.0,
                    "width": 0.4,
                    "height": 0.2,
                    "role": 1,
                    "no_extrusion": false
                }]
            }]
        }]
    });
    let cases = [
        (
            "empty-layers",
            modified(&raw, |value| {
                value["layers"] = Value::Array(Vec::new());
            }),
            "layers",
            "Print.cpp:3382-3411",
        ),
        (
            "missing-region",
            modified(&raw, |value| {
                value["layers"][0]["layer_regions"] = Value::Array(Vec::new());
            }),
            "layer_regions",
            "Print.cpp:7015-7032",
        ),
        (
            "empty-exopolygon",
            modified(&raw, |value| {
                value["layers"][0]["layer_regions"][0]["slices"][0]["expolygon"]["contour"] =
                    Value::Array(Vec::new());
            }),
            "slices[].expolygon",
            "Print.cpp:6286-6300",
        ),
        (
            "empty-perimeters",
            modified(&raw, |value| {
                value["layers"][0]["layer_regions"][0]["perimeters"] = empty_perimeters.clone();
            }),
            "perimeters.entities",
            "Print.cpp:6400-6417",
        ),
        (
            "empty-fills",
            modified(&raw, |value| {
                value["layers"][0]["layer_regions"][0]["fills"] = empty_fills.clone();
            }),
            "fills.entities",
            "Print.cpp:6517-6531",
        ),
        (
            "empty-polyline",
            modified(&raw, |value| {
                value["layers"][0]["layer_regions"][0]["perimeters"] = empty_polyline.clone();
            }),
            "perimeters.entities",
            "Print.cpp:6355-6364",
        ),
        (
            "zero-height",
            modified(&raw, |value| {
                value["layers"][0]["height"] = Value::from(0.0);
            }),
            "layers[0].height",
            "Print.cpp:7006",
        ),
        (
            "layer-id-out-of-range",
            modified(&raw, |value| {
                let layer_count = value["layers"].as_array().unwrap().len();
                value["layers"][1]["layer_id"] = Value::from(layer_count);
            }),
            "layers[1].layer_id",
            "Print.cpp:7006",
        ),
    ];
    for (label, bytes, field, citation) in cases {
        let payload: Value = serde_json::from_slice(&bytes).unwrap();
        assert_loud_failure(
            &root.join(label),
            &name,
            &saved,
            &payload,
            (field, citation),
        );
    }
}

#[test]
fn slicedata_load_out_of_range_group_volume_index_falls_back_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("bad-group-index");
    let saved = save_project(&runner, &root, MK4);
    let (name, raw) = export_cache_named(&runner, &root, &saved);
    let bytes = modified(&raw, |value| {
        value["first_layer_groups"][0]["volume_ids"][0] = Value::from(99);
    });
    let payload = repaired(&bytes);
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
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native: {}",
        combined(&native)
    );
    assert_eq!(ares.status.code(), Some(0), "Ares: {}", combined(&ares));
    assert_eq!(
        files(&case_root.join("ares")),
        files(&case_root.join("native"))
    );
    let native_bytes = fs::read(case_root.join("native/out/plate_1.gcode")).unwrap();
    let ares_bytes = fs::read(case_root.join("ares/out/plate_1.gcode")).unwrap();
    assert_eq!(
        normalized(&ares_bytes, "Ares"),
        normalized(&native_bytes, "OrcaSlicer")
    );
    let mut report = Vec::new();
    compare_result(&mut report, &case_root);
    assert!(report.is_empty(), "volume index mismatch: {report:?}");
}

#[test]
fn slicedata_load_raft_config_and_support_layers_match_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = case_root("raft");
    let saved = save_project(&runner, &root, MK4);
    let (name, raw) = export_cache_named(&runner, &root, &saved);
    let payload = repaired(&raw);
    let raft_saved = with_settings(&saved, &[("raft_layers", "2")]);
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

    let crash_native = root.join("crash-native");
    write_case(&crash_native, &raft_saved, &name, &payload);
    let native = run_bin(runner.bin(), &crash_native, &args);
    assert!(
        !native.status.success(),
        "Native unexpectedly loaded an ordinary cache under raft_layers=2: {}",
        combined(&native)
    );
    assert!(
        !crash_native.join("out/plate_1.gcode").exists(),
        "crashed Native wrote G-code for ordinary cache under raft_layers=2"
    );

    let crash_ares = root.join("crash-ares");
    write_case(&crash_ares, &raft_saved, &name, &payload);
    let ares = run_bin(Path::new(env!("CARGO_BIN_EXE_ares")), &crash_ares, &args);
    let output = combined(&ares);
    assert!(!ares.status.success());
    assert!(!crash_ares.join("out/plate_1.gcode").exists());
    assert!(
        output.contains("support_layers")
            && output.contains("Print.cpp:3557-3586")
            && output.contains("SeamPlacer.cpp:2328-2329"),
        "raft-config refusal lacks field/citations: {output}"
    );

    let export_root = root.join("raft-export");
    let (raft_name, raft_raw) = export_cache_named(&runner, &export_root, &raft_saved);
    let raft_payload = repaired(&raft_raw);
    assert!(
        !raft_payload["support_layers"]
            .as_array()
            .unwrap()
            .is_empty(),
        "raft export must contain cached support layers"
    );
    let reload = root.join("reload");
    let reload_native = reload.join("native");
    write_case(&reload_native, &raft_saved, &raft_name, &raft_payload);
    let native = run_bin(runner.bin(), &reload_native, &args);
    assert!(native.status.success(), "Native: {}", combined(&native));
    let reload_ares = reload.join("ares");
    write_case(&reload_ares, &raft_saved, &raft_name, &raft_payload);
    let ares = run_bin(Path::new(env!("CARGO_BIN_EXE_ares")), &reload_ares, &args);
    assert!(ares.status.success(), "Ares: {}", combined(&ares));
    assert_eq!(files(&reload_ares), files(&reload_native));
    assert_eq!(
        normalized(
            &fs::read(reload_ares.join("out/plate_1.gcode")).unwrap(),
            "Ares"
        ),
        normalized(
            &fs::read(reload_native.join("out/plate_1.gcode")).unwrap(),
            "OrcaSlicer"
        )
    );
    let mut report = Vec::new();
    compare_result(&mut report, &reload);
    assert!(report.is_empty(), "raft reload mismatch: {report:?}");
}
