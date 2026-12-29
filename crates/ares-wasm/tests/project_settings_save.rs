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
