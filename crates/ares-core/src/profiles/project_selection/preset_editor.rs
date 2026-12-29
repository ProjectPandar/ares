use super::{
    PresetConfig, PresetRecord,
    collection::Collection,
    config::scalar,
    loaded::{LoadedCatalog, loaded_catalog},
};
use crate::{ConfigOverrides, ProfileKind, SliceError, project::raw_settings::RawConfigValue};

const PROCESS_VARIANT_KEYS: [&str; 2] = ["print_extruder_id", "print_extruder_variant"];
const MACHINE_VARIANT_KEYS: [&str; 2] = ["printer_extruder_id", "printer_extruder_variant"];
const FILAMENT_VARIANT_KEYS: [&str; 1] = ["filament_extruder_variant"];

pub(super) struct Spec {
    pub(super) kind: ProfileKind,
    pub(super) label: &'static str,
    pub(super) id: &'static str,
    pub(super) variant_keys: &'static [&'static str],
}

pub(super) fn spec(kind: &str) -> Result<Spec, SliceError> {
    match kind {
        "process" => Ok(Spec {
            kind: ProfileKind::Process,
            label: "Process",
            id: "print_settings_id",
            variant_keys: &PROCESS_VARIANT_KEYS,
        }),
        "machine" | "printer" => Ok(Spec {
            kind: ProfileKind::Machine,
            label: "Printer",
            id: "printer_settings_id",
            variant_keys: &MACHINE_VARIANT_KEYS,
        }),
        "filament" => Ok(Spec {
            kind: ProfileKind::Filament,
            label: "Filament",
            id: "filament_settings_id",
            variant_keys: &FILAMENT_VARIANT_KEYS,
        }),
        _ => Err(invalid(format!("Unsupported preset kind {kind:?}"))),
    }
}

pub(super) fn invalid(message: impl Into<String>) -> SliceError {
    SliceError::InvalidInput(message.into())
}

pub(super) fn selected<'a>(
    collection: &'a Collection,
    spec: &Spec,
    name: &str,
) -> Result<&'a PresetRecord, SliceError> {
    collection
        .find(name)
        .map(|at| &collection.records[at])
        .ok_or_else(|| invalid(format!("{} preset {name:?} is not available", spec.label)))
}

fn config_for(loaded: &LoadedCatalog, spec: &Spec, name: &str) -> Result<PresetConfig, SliceError> {
    Ok(selected(loaded.collection(spec.kind)?, spec, name)?
        .config
        .clone())
}

/// The selected tab's resolved config (`Tab.cpp:7233-7267`), independent of any model.
pub fn preset_config(
    catalog_json: &str,
    kind: &str,
    name: &str,
) -> Result<PresetConfig, SliceError> {
    let spec = spec(kind)?;
    let loaded = loaded_catalog(catalog_json)?;
    config_for(&loaded, &spec, name)
}

pub fn process_config(catalog_json: &str, name: &str) -> Result<PresetConfig, SliceError> {
    preset_config(catalog_json, "process", name)
}

fn extruders_count(overrides: &ConfigOverrides) -> Result<Option<i32>, SliceError> {
    let Some(value) = overrides
        .raw_entries()
        .find(|(key, _)| key.as_str() == "extruders_count")
    else {
        return Ok(None);
    };
    let count = scalar(&value.1)?
        .parse::<i32>()
        .map_err(|_| invalid("extruders_count expects an integer"))?;
    if count < 1 {
        return Err(invalid("extruders_count must be at least 1"));
    }
    Ok(Some(count))
}

pub(super) fn draft(
    spec: &Spec,
    original: &PresetConfig,
    overrides: &ConfigOverrides,
) -> Result<(PresetConfig, Option<i32>), SliceError> {
    let mut edited = original.clone();
    let mut count = None;
    for (key, value) in overrides.raw_entries() {
        if spec.kind == ProfileKind::Machine && key == "extruders_count" {
            count = extruders_count(overrides)?;
            continue;
        }
        if !original.0.contains_key(&key)
            || matches!(key.as_str(), "inherits")
            || key == spec.id
            || spec.variant_keys.contains(&key.as_str())
        {
            return Err(invalid(format!(
                "{key} is not an editable {} option",
                spec.label
            )));
        }
        edited.0.insert(key.clone(), value);
    }
    Ok((edited, count))
}

fn nozzle_count(config: &PresetConfig) -> i32 {
    match config.0.get("nozzle_diameter") {
        Some(RawConfigValue::List(values)) => i32::try_from(values.len()).unwrap_or(1).max(1),
        _ => 1,
    }
}

/// `Preset.cpp:4185-4270` deep diff plus `Tab.cpp:1123-1129` synthetic
/// `extruders_count` for a printer.
pub fn preset_dirty_options_deep(
    catalog_json: &str,
    kind: &str,
    name: &str,
    overrides: &ConfigOverrides,
    deep: bool,
) -> Result<Vec<String>, SliceError> {
    let spec = spec(kind)?;
    let original = preset_config(catalog_json, kind, name)?;
    let (edited, count) = draft(&spec, &original, overrides)?;
    let mut result = original.dirty_options_deep(&edited, deep)?;
    if spec.kind == ProfileKind::Machine {
        let reference = nozzle_count(&original);
        let current = count.unwrap_or_else(|| nozzle_count(&edited));
        if current != reference && !result.iter().any(|key| key == "extruders_count") {
            result.push("extruders_count".to_owned());
        }
    }
    Ok(result)
}

pub fn preset_dirty_options(
    catalog_json: &str,
    kind: &str,
    name: &str,
    overrides: &ConfigOverrides,
) -> Result<Vec<String>, SliceError> {
    preset_dirty_options_deep(catalog_json, kind, name, overrides, true)
}

pub fn process_dirty_options(
    catalog_json: &str,
    name: &str,
    overrides: &ConfigOverrides,
) -> Result<Vec<String>, SliceError> {
    preset_dirty_options(catalog_json, "process", name, overrides)
}

pub fn preset_name_taken(catalog_json: &str, kind: &str, name: &str) -> Result<bool, SliceError> {
    let spec = spec(kind)?;
    Ok(loaded_catalog(catalog_json)?
        .catalog
        .name_taken(spec.kind, name))
}

pub fn preset_can_delete(catalog_json: &str, kind: &str, name: &str) -> Result<bool, SliceError> {
    let spec = spec(kind)?;
    Ok(loaded_catalog(catalog_json)?
        .catalog
        .can_delete_user(spec.kind, name))
}
