//! `bundle_structure.json` for `.orca_printer` / `.orca_filament`
//! (`CreatePresetsDialog.cpp:4012-4232`).

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::invalid;
use crate::SliceError;

pub(super) fn printer_bundle(
    (printer, printer_entry): (&str, &str),
    (filaments, processes): (&[String], &[String]),
    assets: &BTreeMap<String, String>,
    (local_time, _): (&str, zip::DateTime),
) -> Result<Vec<u8>, SliceError> {
    let filament_entries = filaments
        .iter()
        .map(|name| format!("filament/{name}.json"))
        .collect::<Vec<_>>();
    let process_entries = processes
        .iter()
        .map(|name| format!("process/{name}.json"))
        .collect::<Vec<_>>();
    let mut structure = json!({
        "bundle_id": format!("offline_{printer}_{local_time}"),
        "bundle_type": "printer config bundle",
        "printer_preset_name": printer,
        "printer_config": [printer_entry],
        "filament_config": filament_entries,
        "process_config": process_entries,
        "version": ""
    });
    if !assets.is_empty() {
        let mut printer_asset = BTreeMap::new();
        printer_asset.insert(printer_entry.to_owned(), assets);
        structure["printer_asset"] =
            serde_json::to_value(printer_asset).map_err(|error| invalid(error.to_string()))?;
    }
    serde_json::to_vec(&structure).map_err(|error| invalid(error.to_string()))
}

pub(super) fn filament_bundle(
    filament_name: &str,
    vendors: &[(String, Vec<String>)],
    (local_time, _): (&str, zip::DateTime),
) -> Result<Vec<u8>, SliceError> {
    let printer_vendor = vendors
        .iter()
        .map(|(vendor, paths)| {
            Value::Object(serde_json::Map::from_iter([
                ("vendor".to_owned(), Value::String(vendor.clone())),
                (
                    "filament_path".to_owned(),
                    Value::Array(paths.iter().cloned().map(Value::String).collect()),
                ),
            ]))
        })
        .collect::<Vec<_>>();
    let structure = json!({
        "bundle_id": format!("offline_{filament_name}_{local_time}"),
        "bundle_type": "filament config bundle",
        "filament_name": filament_name,
        "printer_vendor": printer_vendor,
        "version": ""
    });
    serde_json::to_vec(&structure).map_err(|error| invalid(error.to_string()))
}
