//! Typed reader for the five `orca_published*` model metadata fields
//! (`Plater.cpp:9152-9260`, `bbs_3mf.hpp:164-168`).

use serde::{Deserialize, Serialize};

use crate::project::raw_settings::ProjectSettingsRaw;
use crate::{ConfigOverrides, ConfigSubstitution, project::model_xml::ModelMetadata};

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
    #[serde(skip)]
    pub mixed_placeholder: bool,
}

/// `PublishedExtruderLayout` (`PublishSettings.hpp:101-107`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishedExtruderLayout {
    pub extruder_ids: Vec<i32>,
    pub variants: Vec<String>,
}

/// The opened-window result of a published file (`Plater.cpp:9519-9530,
/// 9656-9690, 16204-16330`): consumed metadata, overlay notices, pending
/// Publish selection and the new-project title/filename/recent policy.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct PublishedOpenReport {
    pub pending_published_keys: Vec<String>,
    pub pending_material_keys: Vec<PublishedMaterialEntry>,
    pub pending_legacy_process: bool,
    pub skipped_keys: Vec<String>,
    pub material_replacements: Vec<String>,
    pub mixed_slot_relocations: std::collections::BTreeMap<usize, usize>,
    pub project_name: String,
    pub project_filename: Option<String>,
    pub recent_entry: Option<String>,
    pub metadata_stripped: bool,
}

impl PublishedOpenReport {
    /// Notification texts built by `Plater.cpp:9656-9680`.
    pub fn notifications(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.skipped_keys.is_empty() {
            let mut message = "Some published settings could not be applied:".to_owned();
            for key in &self.skipped_keys {
                message.push_str("\n-");
                message.push_str(key);
            }
            out.push(message);
        }
        if !self.material_replacements.is_empty() {
            let mut message = "Some filament slots were changed:".to_owned();
            for replacement in &self.material_replacements {
                message.push_str("\n-");
                message.push_str(replacement);
            }
            out.push(message);
        }
        out
    }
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

fn parse_published_config(text: &str) -> (ConfigOverrides, Vec<ConfigSubstitution>) {
    let Ok(entries) = super::embedded_presets::legacy_ini_entries(text.as_bytes()) else {
        return (ConfigOverrides::default(), Vec::new());
    };
    let mut raw = ProjectSettingsRaw::default();
    let mut substitutions = Vec::new();
    for (key, value) in entries {
        let Ok(mut key) = String::from_utf8(key) else {
            continue;
        };
        let Ok(mut value) = String::from_utf8(value) else {
            break;
        };
        crate::options::handle_legacy(&mut key, &mut value);
        if key.is_empty() {
            continue;
        }
        let Some(definition) = crate::option_definition(&key) else {
            continue;
        };
        if let Some((new_value, record)) =
            crate::options::json_deserialize::substitute_wire_value(definition, &value)
        {
            substitutions.push(record);
            value = new_value;
        }
        match crate::options::json_deserialize::decode(definition.kind, &value) {
            Ok(raw_value) => raw.insert(key, raw_value),
            Err(_) => {
                if let Ok(default) = crate::options::json_deserialize::decode(
                    definition.kind,
                    definition.default_wire_value,
                ) {
                    raw.insert(key, default);
                }
                break;
            }
        }
    }
    super::settings::normalize_embedded(&mut raw, &mut substitutions);
    raw.normalize_filament_values_to_variants();
    let config = ConfigOverrides::from_raw_map(raw.into_entries()).unwrap_or_default();
    (config, substitutions)
}

/// Reads the five published metadata fields, isolating malformed fields as the
/// native loader does (`Plater.cpp:9152-9260`). Returns `None` unless the last
/// `orca_published` entry is exactly `1`.
pub fn parse_published_metadata_with_substitutions(
    entries: &[ModelMetadata],
) -> (Option<PublishedConfig>, Vec<ConfigSubstitution>) {
    if last_value(entries, "orca_published") != Some("1") {
        return (None, Vec::new());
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
    let mut substitutions = Vec::new();
    if let Some(payload) = last_value(entries, "orca_published_config") {
        let (parsed, config_substitutions) = parse_published_config(payload);
        config.config = parsed;
        substitutions.extend(config_substitutions);
    }
    (Some(config), substitutions)
}

/// Parses a published file's metadata from `(name, value)` pairs.
pub fn parse_published_metadata_pairs(
    entries: &[(impl AsRef<str>, impl AsRef<str>)],
) -> Option<PublishedConfig> {
    parse_published_metadata_pairs_with_substitutions(entries).0
}

pub fn parse_published_metadata_pairs_with_substitutions(
    entries: &[(impl AsRef<str>, impl AsRef<str>)],
) -> (Option<PublishedConfig>, Vec<ConfigSubstitution>) {
    let metadata = entries
        .iter()
        .map(|(name, value)| ModelMetadata {
            name: name.as_ref().to_owned(),
            value: value.as_ref().to_owned(),
        })
        .collect::<Vec<_>>();
    parse_published_metadata_with_substitutions(&metadata)
}
