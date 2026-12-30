//! Browser-side project save must not add CLI-only `option(..., true)` keys
//! (`OrcaSlicer.cpp:1822-1899` only runs in the CLI `run()`).
use std::io::{Cursor, Read, Write};

use serde_json::{Map, Value};

const S: &[u8] = include_bytes!("../../../tests/parity/interface-shells/two-region-prism.3mf");

fn project_settings(bytes: &[u8]) -> Map<String, Value> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut member = archive.by_name("Metadata/project_settings.config").unwrap();
    let mut data = String::new();
    member.read_to_string(&mut data).unwrap();
    serde_json::from_str(&data).unwrap()
}

fn without_cli_keys() -> (Vec<u8>, Map<String, Value>) {
    let mut input = zip::ZipArchive::new(Cursor::new(S)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let mut original = None;
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut map: Map<String, Value> = serde_json::from_slice(&data).unwrap();
            for key in [
                "printer_model",
                "printer_extruder_variant",
                "print_extruder_variant",
                "upward_compatible_machine",
                "print_compatible_printers",
                "different_settings_to_system",
                "printable_area",
            ] {
                map.remove(key);
            }
            original = Some(map.clone());
            data = serde_json::to_vec(&map).unwrap();
        }
        let options =
            zip::write::SimpleFileOptions::default().compression_method(member.compression());
        output.start_file(name, options).unwrap();
        output.write_all(&data).unwrap();
    }
    (output.finish().unwrap().into_inner(), original.unwrap())
}

#[test]
fn browser_save_keeps_project_without_printer_model_unchanged() {
    let (bytes, original) = without_cli_keys();
    let session = ares_wasm::PlaterSession::from_bytes(bytes, "input.3mf".to_owned()).unwrap();
    let saved = session.save_project(None, None, None).unwrap();
    let saved = project_settings(&saved);
    for key in ["print_compatible_printers", "different_settings_to_system"] {
        assert!(
            !saved.contains_key(key),
            "CLI key leaked into browser save: {key}"
        );
    }
    assert_eq!(
        saved.get("printer_model"),
        Some(&Value::String(String::new())),
        "printer_model must stay the FullPrintConfig default"
    );
    assert_eq!(
        saved.get("printer_settings_id"),
        original.get("printer_settings_id")
    );
    assert_eq!(
        saved.get("filament_settings_id"),
        original.get("filament_settings_id")
    );
}

#[test]
fn browser_save_keeps_spiral_values_unnormalized() {
    let mut input = zip::ZipArchive::new(Cursor::new(S)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut map: Map<String, Value> = serde_json::from_slice(&data).unwrap();
            map.insert("spiral_mode".into(), Value::String("1".into()));
            map.insert("wall_loops".into(), Value::String("3".into()));
            map.insert("alternate_extra_wall".into(), Value::String("1".into()));
            map.insert("top_shell_layers".into(), Value::String("5".into()));
            map.insert("sparse_infill_density".into(), Value::String("20%".into()));
            map.insert("resolution".into(), Value::String("0.0005".into()));
            map.insert(
                "retract_when_changing_layer".into(),
                serde_json::json!(["1"]),
            );
            data = serde_json::to_vec(&map).unwrap();
        }
        let options =
            zip::write::SimpleFileOptions::default().compression_method(member.compression());
        output.start_file(name, options).unwrap();
        output.write_all(&data).unwrap();
    }
    let bytes = output.finish().unwrap().into_inner();
    let session = ares_wasm::PlaterSession::from_bytes(bytes, "input.3mf".to_owned()).unwrap();
    let saved = project_settings(&session.save_project(None, None, None).unwrap());
    for (key, expected) in [
        ("spiral_mode", Value::String("1".into())),
        ("wall_loops", Value::String("3".into())),
        ("alternate_extra_wall", Value::String("1".into())),
        ("top_shell_layers", Value::String("5".into())),
        ("sparse_infill_density", Value::String("20%".into())),
        ("resolution", Value::String("0.0005".into())),
        ("retract_when_changing_layer", serde_json::json!(["1"])),
    ] {
        assert_eq!(
            saved.get(key),
            Some(&expected),
            "browser save normalized {key}"
        );
    }
}
