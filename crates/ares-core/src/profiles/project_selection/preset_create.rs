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
mod options;
mod printer;
pub use choices::{
    FilamentBaseChoice, FilamentCreateChoices, PrinterFilamentChoice, PrinterPresetRow,
    filament_create_choices,
};
pub use clone::{
    CloneFilamentPresetsRequest, CloneFilamentPresetsResult, FilamentCloneRow,
    FilamentCloneRowResult, clone_presets_for_filament,
};
pub use edit::{FilamentEditGroup, FilamentEditInfo, filament_edit_groups};
pub use options::{filament_blocked_keys, filament_vendors_sorted};
pub use printer::{
    CreatePrinterPresetsRequest, PrinterCreateInput, PrinterCreatePlan, create_printer_presets,
    generate_process_presets_data, printer_create_plan,
};

const SPECIAL_KEYS: [char; 6] = ['\n', '\t', '\r', '\x0b', '@', ';'];

pub(super) fn effective_filament_id(
    collection: &super::collection::Collection,
    record: &super::collection::PresetRecord,
) -> String {
    fn resolve(
        collection: &super::collection::Collection,
        record: &super::collection::PresetRecord,
        depth: usize,
    ) -> String {
        if depth < 20
            && let parent = raw_string(record.config.0.get("inherits"))
            && !parent.is_empty()
            && let Some(index) = collection.find(&parent)
        {
            let inherited = resolve(collection, &collection.records[index], depth + 1);
            if !inherited.is_empty() {
                return inherited;
            }
        }
        record.filament_id.clone()
    }
    resolve(collection, record, 0)
}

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
    vendor = ascii_trim(&vendor).to_owned();
    let serial = ascii_trim(&serial).to_owned();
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
    let alias_exists = filament_alias_exists(catalog_json, &preset_name)?;
    Ok(FilamentCreatePlan {
        vendor,
        filament_type: input.filament_type.clone(),
        serial,
        preset_name,
        alias_exists,
    })
}

fn ascii_trim(v: &str) -> &str {
    v.trim_matches(|c: char| c.is_ascii_whitespace())
}
fn system_alias(name: &str, explicit: &str) -> String {
    if !explicit.is_empty() {
        return explicit.to_owned();
    }
    name.split_once('@').map_or(name.to_owned(), |(prefix, _)| {
        prefix
            .trim_end_matches(|c: char| c.is_ascii_whitespace())
            .to_owned()
    })
}

fn user_alias(name: &str, inherits: &str) -> String {
    let bare = name.rsplit('/').next().unwrap_or(name);
    if !inherits.is_empty() {
        return bare.to_owned();
    }
    let Some((prefix, _)) = bare.split_once('@') else {
        return bare.to_owned();
    };
    let trimmed = prefix.trim_end_matches(|c: char| c.is_ascii_whitespace());
    if trimmed.is_empty() {
        bare.to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub fn filament_alias_exists(catalog_json: &str, name: &str) -> Result<bool, SliceError> {
    let loaded = loaded_catalog(catalog_json)?;
    Ok(loaded
        .collection(ProfileKind::Filament)?
        .records
        .iter()
        .filter(|r| !r.default)
        .any(|r| {
            let alias = if r.system {
                let explicit = loaded
                    .catalog
                    .selectable_position(ProfileKind::Filament, &r.name)
                    .map(|p| loaded.catalog.document(p))
                    .and_then(|d| d.fields.get("alias"))
                    .and_then(|v| match v {
                        RawConfigValue::Text(t) => Some(t.clone()),
                        _ => None,
                    })
                    .unwrap_or_default();
                system_alias(&r.name, &explicit)
            } else {
                user_alias(&r.name, &raw_string(r.config.0.get("inherits")))
            };
            alias == name
        }))
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct FilamentIdEntry {
    pub name: String,
    pub filament_id: String,
}
#[derive(Clone, Debug, Serialize)]
pub struct GeneratedPreset {
    pub kind: &'static str,
    pub name: String,
    pub document: serde_json::Value,
}
#[derive(Clone, Debug, Serialize)]
pub struct ClonePresetsResult {
    pub presets: Vec<GeneratedPreset>,
    pub failures: Vec<String>,
}
fn name_bytes(name: &str) -> Option<&[u8]> {
    let b = name.as_bytes();
    let i = b.iter().position(|x| *x == b'@')?;
    Some(&b[..i.saturating_sub(1)])
}
fn id_sources(
    catalog_json: &str,
    table_json: &str,
) -> Result<BTreeMap<String, BTreeSet<Vec<u8>>>, SliceError> {
    let loaded = loaded_catalog(catalog_json)?;
    let table: Vec<FilamentIdEntry> = if table_json.is_empty() {
        Vec::new()
    } else {
        serde_json::from_str(table_json)
            .map_err(|e| invalid(format!("invalid filament id table: {e}")))?
    };
    let mut ids: BTreeMap<String, BTreeSet<Vec<u8>>> = BTreeMap::new();
    for e in table {
        if e.filament_id != "null" {
            ids.entry(e.filament_id)
                .or_default()
                .insert(e.name.into_bytes());
        }
    }
    for r in loaded
        .collection(ProfileKind::Filament)?
        .records
        .iter()
        .filter(|r| !r.default)
    {
        let Some(n) = name_bytes(&r.name) else {
            continue;
        };
        let filament_id = effective_filament_id(loaded.collection(ProfileKind::Filament)?, r);
        if !filament_id.is_empty() && filament_id != "null" {
            ids.entry(filament_id).or_default().insert(n.to_vec());
        }
    }
    Ok(ids)
}
fn md5_hex(v: &[u8]) -> String {
    let d = Md5::digest(v);
    let mut s = String::new();
    use std::fmt::Write;
    for b in d {
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}
pub fn filament_create_id(
    catalog_json: &str,
    table_json: &str,
    vendor_type_serial: &str,
    mut now: impl FnMut() -> String,
) -> Result<String, SliceError> {
    let ids = id_sources(catalog_json, table_json)?;
    let n = vendor_type_serial.as_bytes();
    if let Some((id, _)) = ids.iter().find(|(_, names)| names.contains(n)) {
        return Ok(id.clone());
    }
    let mut ts: Option<String> = None;
    loop {
        let mut input = n.to_vec();
        if let Some(t) = ts.as_deref() {
            input.extend_from_slice(t.as_bytes());
        }
        let id = format!("P{}", &md5_hex(&input)[..7]);
        match ids.get(&id) {
            Some(names) if !names.contains(&n.to_vec()) => {
                ts = Some(now());
            }
            _ => return Ok(id),
        }
    }
}
pub fn filament_create_id_step(
    catalog_json: &str,
    table_json: &str,
    vendor_type_serial: &str,
    timestamp: Option<&str>,
) -> Result<Option<String>, SliceError> {
    let ids = id_sources(catalog_json, table_json)?;
    let n = vendor_type_serial.as_bytes();
    if let Some((id, _)) = ids.iter().find(|(_, names)| names.contains(n)) {
        return Ok(Some(id.clone()));
    }
    let mut input = n.to_vec();
    if let Some(t) = timestamp {
        input.extend_from_slice(t.as_bytes());
    }
    let id = format!("P{}", &md5_hex(&input)[..7]);
    Ok(match ids.get(&id) {
        Some(names) if !names.contains(&n.to_vec()) => None,
        _ => Some(id),
    })
}
