//! Typed reader for the five `orca_published*` model metadata fields
//! (`Plater.cpp:9152-9260`, `bbs_3mf.hpp:164-168`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{ConfigOverrides, SliceError, project::model_xml::ModelMetadata};

fn default_material_slot() -> i32 {
    -1
}

/// One `orca_published_material_keys` entry (`Plater.cpp:9168-9223`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedMaterialEntry {
    pub filament_type: String,
    pub filament_vendor: String,
    pub filament_id: String,
    pub setting_id: String,
    pub preset_name: String,
    #[serde(default = "default_material_slot")]
    pub slot: i32,
    pub keys: Vec<String>,
    pub full: bool,
    pub full_keys: Vec<String>,
    pub publish_type: bool,
    pub publish_type_value: String,
    pub publish_color: bool,
    pub color: String,
}

/// `PublishedExtruderLayout` (`PublishSettings.hpp:101-107`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedExtruderLayout {
    pub extruder_ids: Vec<i32>,
    pub variants: Vec<String>,
}

/// The parsed published metadata (`PublishedConfig`, `PresetBundle.hpp:186-212`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PublishedConfig {
    pub published: bool,
    pub published_keys: Vec<String>,
    pub material_keys: Vec<PublishedMaterialEntry>,
    pub printer_layout: PublishedExtruderLayout,
    pub print_layout: PublishedExtruderLayout,
    pub config: ConfigOverrides,
    #[serde(skip)]
    pub config_ini: BTreeMap<String, String>,
}

fn last_value<'a>(entries: &'a [ModelMetadata], name: &str) -> Option<&'a str> {
    entries
        .iter()
        .rev()
        .find(|entry| entry.name == name)
        .map(|entry| entry.value.as_str())
}

fn string_array(value: &serde_json::Value) -> Vec<String> {
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn parse_material_entry(item: &serde_json::Value) -> PublishedMaterialEntry {
    let mut entry = PublishedMaterialEntry {
        slot: -1,
        ..PublishedMaterialEntry::default()
    };
    let Some(object) = item.as_object() else {
        return entry;
    };
    if let Some(material) = object
        .get("material")
        .and_then(serde_json::Value::as_object)
    {
        let string = |key: &str| {
            material
                .get(key)
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        entry.filament_type = string("filament_type");
        entry.filament_vendor = string("filament_vendor");
        entry.filament_id = string("filament_id");
        entry.setting_id = string("setting_id");
        entry.preset_name = string("name");
    }
    if let Some(slot) = object.get("slot").and_then(serde_json::Value::as_i64)
        && let Ok(slot) = i32::try_from(slot)
    {
        entry.slot = slot;
    }
    if let Some(keys) = object.get("keys") {
        entry.keys = string_array(keys);
    }
    entry.full = object
        .get("full")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    if let Some(keys) = object.get("full_keys") {
        entry.full_keys = string_array(keys);
    }
    entry.publish_type = object
        .get("publish_type")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    entry.publish_type_value = object
        .get("type")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_owned();
    entry.publish_color = object
        .get("publish_color")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    entry.color = object
        .get("color")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_owned();
    entry
}

fn parse_layout(
    object: &serde_json::Map<String, serde_json::Value>,
    ids: &str,
    variants: &str,
) -> Result<PublishedExtruderLayout, ()> {
    let extruder_ids = object
        .get(ids)
        .and_then(serde_json::Value::as_array)
        .ok_or(())?
        .iter()
        .map(|item| {
            item.as_i64()
                .and_then(|value| i32::try_from(value).ok())
                .ok_or(())
        })
        .collect::<Result<Vec<_>, _>>()?;
    let variant_list = object
        .get(variants)
        .and_then(serde_json::Value::as_array)
        .ok_or(())?
        .iter()
        .map(|item| item.as_str().map(str::to_owned).ok_or(()))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(PublishedExtruderLayout {
        extruder_ids,
        variants: variant_list,
    })
}

fn parse_ini(text: &str) -> Result<BTreeMap<String, String>, ()> {
    let mut values = BTreeMap::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty()
            || line.starts_with(';')
            || line.starts_with('#')
            || line.starts_with('[')
        {
            continue;
        }
        let (key, value) = line.split_once('=').ok_or(())?;
        let key = key.trim();
        if key.is_empty() {
            return Err(());
        }
        values.insert(key.to_owned(), value.trim().to_owned());
    }
    Ok(values)
}

fn config_from_ini(values: &BTreeMap<String, String>) -> ConfigOverrides {
    let mut result = ConfigOverrides::default();
    for (key, value) in values {
        if crate::option_definition(key).is_none() {
            continue;
        }
        let mut one = serde_json::Map::new();
        one.insert(key.clone(), serde_json::Value::String(value.clone()));
        let bytes = serde_json::to_vec(&serde_json::Value::Object(one)).unwrap_or_default();
        if let Ok(parsed) = ConfigOverrides::from_json(&bytes) {
            result.extend_overrides(&parsed);
        }
    }
    result
}

/// Reads the five published metadata fields, isolating malformed fields as the
/// native loader does (`Plater.cpp:9152-9260`). Returns `None` unless the last
/// `orca_published` entry is exactly `1`.
pub fn parse_published_metadata(entries: &[ModelMetadata]) -> Option<PublishedConfig> {
    if last_value(entries, "orca_published") != Some("1") {
        return None;
    }
    let mut config = PublishedConfig {
        published: true,
        ..PublishedConfig::default()
    };
    if let Some(keys) = last_value(entries, "orca_published_keys")
        && let Ok(value) = serde_json::from_str::<serde_json::Value>(keys)
    {
        config.published_keys = string_array(&value);
    }
    if let Some(materials) = last_value(entries, "orca_published_material_keys")
        && let Ok(value) = serde_json::from_str::<serde_json::Value>(materials)
        && let Some(array) = value.as_array()
    {
        config.material_keys = array
            .iter()
            .filter(|item| item.is_object())
            .map(parse_material_entry)
            .collect();
    }
    if let Some(layout) = last_value(entries, "orca_published_extruder_layout")
        && let Ok(value) = serde_json::from_str::<serde_json::Value>(layout)
        && let Some(object) = value.as_object()
    {
        if let Ok(parsed) = parse_layout(object, "extruder_ids", "variants") {
            config.printer_layout = parsed;
        }
        if object.contains_key("print_extruder_ids")
            && object.contains_key("print_variants")
            && let Ok(parsed) = parse_layout(object, "print_extruder_ids", "print_variants")
        {
            config.print_layout = parsed;
        }
    }
    if let Some(payload) = last_value(entries, "orca_published_config")
        && let Ok(values) = parse_ini(payload)
    {
        config.config = config_from_ini(&values);
        config.config_ini = values;
    }
    Some(config)
}

/// Parses a published file's metadata from `(name, value)` pairs.
pub fn parse_published_metadata_pairs(
    entries: &[(impl AsRef<str>, impl AsRef<str>)],
) -> Option<PublishedConfig> {
    let metadata = entries
        .iter()
        .map(|(name, value)| ModelMetadata {
            name: name.as_ref().to_owned(),
            value: value.as_ref().to_owned(),
        })
        .collect::<Vec<_>>();
    parse_published_metadata(&metadata)
}

impl PublishedConfig {
    /// Converts the parsed payload to a `SliceError` wrapper when needed by callers.
    pub fn config(&self) -> Result<&ConfigOverrides, SliceError> {
        Ok(&self.config)
    }
}
