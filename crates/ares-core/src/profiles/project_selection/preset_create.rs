//! Preset creation rules from `CreatePresetsDialog.cpp` and
//! `PresetCollection::clone_presets*` (`Preset.cpp:3353-3452`).

use std::collections::{BTreeMap, BTreeSet};

use super::loaded::loaded_catalog;
use super::preset_editor::invalid;
use crate::project::raw_settings::RawConfigValue;
use crate::{ProfileKind, SliceError};
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};

mod choices;
mod clone;
mod edit;
mod printer;
pub use choices::{
    FilamentBaseChoice, FilamentCreateChoices, PrinterFilamentChoice, PrinterPresetRow,
    filament_create_choices,
};
pub use clone::{
    CloneFilamentPresetsRequest, ClonePresetsResult, FilamentCloneSource, GeneratedPreset,
    clone_presets_for_filament,
};
pub use edit::{FilamentEditGroup, FilamentEditInfo, filament_edit_groups};
pub use printer::{
    CreatePrinterPresetsRequest, PrinterCreateInput, PrinterCreatePlan, create_printer_presets,
    generate_process_presets_data, printer_create_plan,
};

const SPECIAL_KEYS: [char; 6] = ['\n', '\t', '\r', '\x0b', '@', ';'];
const NOZZLES: [(&str, f32); 13] = [
    ("0.15", 0.15),
    ("0.2", 0.2),
    ("0.25", 0.25),
    ("0.3", 0.3),
    ("0.35", 0.35),
    ("0.4", 0.4),
    ("0.5", 0.5),
    ("0.6", 0.6),
    ("0.75", 0.75),
    ("0.8", 0.8),
    ("1.0", 1.0),
    ("1.2", 1.2),
    ("1.75", 1.75),
];

pub(super) fn raw_string(value: Option<&RawConfigValue>) -> String {
    match value {
        Some(RawConfigValue::Text(text)) => text.clone(),
        Some(RawConfigValue::List(values)) => values
            .first()
            .and_then(|value| match value {
                RawConfigValue::Text(text) => Some(text.clone()),
                _ => None,
            })
            .unwrap_or_default(),
        _ => String::new(),
    }
}

pub fn remove_special_key(value: &str) -> String {
    value
        .chars()
        .filter(|character| !SPECIAL_KEYS.contains(character))
        .collect()
}

pub fn all_digits(value: &str) -> bool {
    !value.is_empty() && value.chars().all(|character| character.is_ascii_digit())
}

pub fn filament_create_name(vendor: &str, filament_type: &str, serial: &str) -> String {
    let type_name = if filament_type == "PLA-AERO" {
        "PLA Aero"
    } else {
        filament_type
    };
    format!("{vendor} {type_name} {serial}")
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct FilamentCreateInput {
    pub vendor: String,
    pub custom_vendor: bool,
    pub filament_type: String,
    pub serial: String,
    pub has_selection: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct FilamentCreatePlan {
    pub vendor: String,
    pub filament_type: String,
    pub serial: String,
    pub preset_name: String,
    pub alias_exists: bool,
}

pub fn filament_create_plan(
    catalog_json: &str,
    input: &FilamentCreateInput,
) -> Result<FilamentCreatePlan, SliceError> {
    let mut vendor = input.vendor.clone();
    if !input.custom_vendor {
        if vendor.is_empty() {
            return Err(invalid("Vendor is not selected; please reselect vendor."));
        }
    } else if vendor.is_empty() {
        return Err(invalid(
            "Custom vendor missing; please input custom vendor.",
        ));
    } else if vendor == "Bambu" || vendor == "Generic" {
        return Err(invalid(
            "\"Bambu\" or \"Generic\" cannot be used as a Vendor for custom filaments.",
        ));
    }
    if input.filament_type.is_empty() {
        return Err(invalid(
            "Filament type is not selected, please reselect type.",
        ));
    }
    if input.serial.is_empty() {
        return Err(invalid("Filament serial missing; please input serial."));
    }
    vendor = remove_special_key(&vendor);
    let serial = remove_special_key(&input.serial);
    if vendor.is_empty() || serial.is_empty() {
        return Err(invalid(
            "There may be disallowed characters in the vendor or serial input of the filament. Please delete and re-enter.",
        ));
    }
    vendor = vendor.trim().to_owned();
    let serial = serial.trim().to_owned();
    if vendor.is_empty() || serial.is_empty() {
        return Err(invalid(
            "All inputs in the custom vendor or serial are spaces. Please re-enter.",
        ));
    }
    if input.custom_vendor && all_digits(&vendor) {
        return Err(invalid("The vendor cannot be a number; please re-enter."));
    }
    if !input.has_selection {
        return Err(invalid(
            "You have not selected a printer or preset yet. Please select at least one.",
        ));
    }
    let preset_name = filament_create_name(&vendor, &input.filament_type, &serial);
    let loaded = loaded_catalog(catalog_json)?;
    let alias_exists = loaded
        .catalog
        .alias_taken(ProfileKind::Filament, &preset_name, None, None);
    Ok(FilamentCreatePlan {
        vendor,
        filament_type: input.filament_type.clone(),
        serial,
        preset_name,
        alias_exists,
    })
}

fn md5_hex(value: &str) -> String {
    let digest = Md5::digest(value.as_bytes());
    let mut text = String::with_capacity(32);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut text, "{byte:02x}");
    }
    text
}

fn filament_name(preset_name: &str) -> Option<String> {
    let index = preset_name.find('@')?;
    Some(if index == 0 {
        preset_name.to_owned()
    } else {
        preset_name[..index - 1].to_owned()
    })
}

pub fn filament_create_id(
    catalog_json: &str,
    vendor_type_serial: &str,
    timestamp: &str,
) -> Result<String, SliceError> {
    let loaded = loaded_catalog(catalog_json)?;
    let collection = loaded.collection(ProfileKind::Filament)?;
    let mut ids: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for record in collection.records.iter().filter(|record| !record.default) {
        let Some(name) = filament_name(&record.name) else {
            continue;
        };
        if name == vendor_type_serial && record.filament_id != "null" {
            return Ok(record.filament_id.clone());
        }
        ids.entry(record.filament_id.clone())
            .or_default()
            .insert(name);
    }
    let mut id = format!("P{}", &md5_hex(vendor_type_serial)[..7]);
    while let Some(names) = ids.get(&id) {
        if names.contains(vendor_type_serial) {
            break;
        }
        id = format!(
            "P{}",
            &md5_hex(&format!("{vendor_type_serial}{timestamp}"))[..7]
        );
    }
    Ok(id)
}
