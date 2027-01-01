use std::collections::BTreeMap;

use serde::Serialize;

use super::super::loaded::loaded_catalog;
use crate::project::raw_settings::RawConfigValue;
use crate::{ProfileKind, SliceError};

fn raw_string(value: Option<&RawConfigValue>) -> String {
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

#[derive(Clone, Debug, Serialize)]
pub struct FilamentEditGroup {
    pub printer: String,
    pub presets: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct FilamentEditInfo {
    pub filament_id: String,
    pub vendor: String,
    pub filament_type: String,
    pub serial: String,
    pub groups: Vec<FilamentEditGroup>,
    pub presets: Vec<String>,
}

fn filament_serial(base: &str, shown: &str) -> String {
    let Some(index) = base.find(shown) else {
        return String::new();
    };
    let mut value = base[index + shown.len()..].to_owned();
    if value.len() > 2 && value.starts_with(' ') {
        value.remove(0);
    }
    value
}

pub fn filament_edit_groups(
    catalog_json: &str,
    filament_id: &str,
) -> Result<FilamentEditInfo, SliceError> {
    let loaded = loaded_catalog(catalog_json)?;
    let collection = loaded.collection(ProfileKind::Filament)?;
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut info: Option<(String, String, String)> = None;
    let mut all = Vec::new();
    for record in collection
        .records
        .iter()
        .filter(|record| !record.default && !record.system && record.filament_id == filament_id)
    {
        all.push(record.name.clone());
        let base = record
            .name
            .find(" @")
            .map_or(record.name.clone(), |index| record.name[..index].to_owned());
        if info.is_none() {
            let vendor = raw_string(record.config.0.get("filament_vendor"));
            let kind = raw_string(record.config.0.get("filament_type"));
            let shown = if kind == "PLA-AERO" {
                "PLA Aero"
            } else {
                kind.as_str()
            };
            let serial = filament_serial(&base, shown);
            info = Some((vendor, kind, serial));
        }
        for printer in raw_strings(record.config.0.get("compatible_printers")) {
            groups.entry(printer).or_default().push(record.name.clone());
        }
    }
    let (vendor, filament_type, serial) = info.unwrap_or_default();
    Ok(FilamentEditInfo {
        filament_id: filament_id.to_owned(),
        vendor,
        filament_type,
        serial,
        groups: groups
            .into_iter()
            .map(|(printer, presets)| FilamentEditGroup { printer, presets })
            .collect(),
        presets: all,
    })
}

fn raw_strings(value: Option<&RawConfigValue>) -> Vec<String> {
    match value {
        Some(RawConfigValue::List(values)) => values
            .iter()
            .filter_map(|value| match value {
                RawConfigValue::Text(text) => Some(text.clone()),
                _ => None,
            })
            .collect(),
        Some(RawConfigValue::Text(text)) if !text.is_empty() => vec![text.clone()],
        _ => Vec::new(),
    }
}
