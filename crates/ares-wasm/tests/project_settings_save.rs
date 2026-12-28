//! Browser-side project save must not add CLI-only `option(..., true)` keys
//! (`OrcaSlicer.cpp:1822-1899` only runs in the CLI `run()`).
use std::io::{Cursor, Read, Write};

use ares_core::{ConfigOverrides, GenerationMetadata, PlaterSlice, SlicerContext};
use ares_wasm::{PlaterSession, SliceOutput};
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
    let saved = session.save_project(None).unwrap();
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

const PRIVATE_HOST_VALUES: [(&str, &str); 7] = [
    ("print_host", "http://browser-secret.invalid:7125"),
    ("print_host_webui", "https://browser-secret.invalid/ui"),
    ("printhost_apikey", "BROWSER_SECRET_APIKEY"),
    ("printhost_cafile", "BROWSER_SECRET_CAFILE"),
    ("printhost_user", "BROWSER_SECRET_USER"),
    ("printhost_password", "BROWSER_SECRET_PASSWORD"),
    ("printhost_port", "BROWSER_SECRET_PORT"),
];

fn with_host_fields(machine_start: Option<&str>) -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(S)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut member = input.by_index(index).unwrap();
        let name = member.name().to_owned();
        let mut data = Vec::new();
        member.read_to_end(&mut data).unwrap();
        if name == "Metadata/project_settings.config" {
            let mut map: Map<String, Value> = serde_json::from_slice(&data).unwrap();
            for (key, value) in PRIVATE_HOST_VALUES {
                map.insert(key.to_owned(), Value::String(value.to_owned()));
            }
            if let Some(machine_start) = machine_start {
                map.insert(
                    "machine_start_gcode".to_owned(),
                    Value::String(machine_start.to_owned()),
                );
            }
            data = serde_json::to_vec(&map).unwrap();
        }
        let options =
            zip::write::SimpleFileOptions::default().compression_method(member.compression());
        output.start_file(name, options).unwrap();
        output.write_all(&data).unwrap();
    }
    output.finish().unwrap().into_inner()
}

fn assert_no_private_hosts(bytes: &[u8], what: &str) {
    for (key, value) in PRIVATE_HOST_VALUES {
        for needle in [key.as_bytes(), value.as_bytes()] {
            assert!(
                !bytes.windows(needle.len()).any(|window| window == needle),
                "{what} leaked {key}"
            );
        }
    }
}

#[test]
fn browser_save_strips_private_host_fields() {
    let session =
        PlaterSession::from_bytes(with_host_fields(None), "input.3mf".to_owned()).unwrap();
    let saved = session.save_project(None).unwrap();
    assert_no_private_hosts(&saved, "saved project");
}

#[tokio::test]
async fn browser_slice_gcode_strips_private_host_fields() {
    let session =
        PlaterSession::from_bytes(with_host_fields(None), "input.3mf".to_owned()).unwrap();
    let output = session.slice_processed(Some(1), None, None).await.unwrap();
    let mut output: SliceOutput = output;
    let gcode = output.take_gcode();
    assert!(!gcode.is_empty());
    assert_no_private_hosts(&gcode, "sliced G-code");
}

#[tokio::test]
async fn browser_slice_does_not_expand_private_host_placeholders() {
    let session = ares_core::PlaterSession::load(with_host_fields(Some(
        "M104 S200 ;{print_host} {printhost_apikey}\n",
    )))
    .unwrap();
    let overrides = ConfigOverrides::default();
    let result = ares_core::slice_plater_plate(
        &session,
        PlaterSlice {
            plate: Some(1),
            overrides: &overrides,
            validate_print: true,
        },
        GenerationMetadata::default(),
        SlicerContext::new(0),
    )
    .await;
    if let Ok(processed) = result {
        assert!(!processed.gcode.is_empty());
        assert_no_private_hosts(&processed.gcode, "sliced G-code");
    }
}
