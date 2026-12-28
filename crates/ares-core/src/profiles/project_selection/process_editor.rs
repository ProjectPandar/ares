use std::collections::BTreeMap;

use super::{
    PresetConfig, PresetRecord,
    collection::{Collection, load_config},
    config::scalar,
    loaded::{LoadedCatalog, loaded_catalog},
};
use crate::{ConfigOverrides, ProfileKind, SliceError, project::raw_settings::RawConfigValue};

const PROCESS_VARIANT_KEYS: [&str; 2] = ["print_extruder_id", "print_extruder_variant"];
const MACHINE_VARIANT_KEYS: [&str; 2] = ["printer_extruder_id", "printer_extruder_variant"];
const FILAMENT_VARIANT_KEYS: [&str; 1] = ["filament_extruder_variant"];

struct Spec {
    kind: ProfileKind,
    label: &'static str,
    type_name: &'static str,
    id: &'static str,
    variant_keys: &'static [&'static str],
}

fn spec(kind: &str) -> Result<Spec, SliceError> {
    match kind {
        "process" => Ok(Spec {
            kind: ProfileKind::Process,
            label: "Process",
            type_name: "process",
            id: "print_settings_id",
            variant_keys: &PROCESS_VARIANT_KEYS,
        }),
        "machine" | "printer" => Ok(Spec {
            kind: ProfileKind::Machine,
            label: "Printer",
            type_name: "machine",
            id: "printer_settings_id",
            variant_keys: &MACHINE_VARIANT_KEYS,
        }),
        "filament" => Ok(Spec {
            kind: ProfileKind::Filament,
            label: "Filament",
            type_name: "filament",
            id: "filament_settings_id",
            variant_keys: &FILAMENT_VARIANT_KEYS,
        }),
        _ => Err(invalid(format!("Unsupported preset kind {kind:?}"))),
    }
}

fn invalid(message: impl Into<String>) -> SliceError {
    SliceError::InvalidInput(message.into())
}

fn selected<'a>(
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

/// The selected tab's resolved config (Tab.cpp:7233-7267), independent of any model.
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

fn draft(
    spec: &Spec,
    original: &PresetConfig,
    overrides: &ConfigOverrides,
) -> Result<PresetConfig, SliceError> {
    let mut edited = original.clone();
    for (key, value) in overrides.raw_entries() {
        if !original.0.contains_key(key)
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
    Ok(edited)
}

/// Preset.cpp:4072-4079: compare the edited copy to its selected reference by option value.
pub fn preset_dirty_options(
    catalog_json: &str,
    kind: &str,
    name: &str,
    overrides: &ConfigOverrides,
) -> Result<Vec<String>, SliceError> {
    let spec = spec(kind)?;
    let original = preset_config(catalog_json, kind, name)?;
    original.diff(&draft(&spec, &original, overrides)?)
}

pub fn process_dirty_options(
    catalog_json: &str,
    name: &str,
    overrides: &ConfigOverrides,
) -> Result<Vec<String>, SliceError> {
    preset_dirty_options(catalog_json, "process", name, overrides)
}

fn check_name(loaded: &LoadedCatalog, spec: &Spec, name: &str) -> Result<(), SliceError> {
    // SavePresetDialog.cpp:202-293, without overwrite; preserve the name verbatim.
    if name.is_empty() || name.starts_with(' ') || name.ends_with(' ') {
        return Err(invalid(
            "Enter a preset name without leading or trailing spaces.",
        ));
    }
    if name.contains(|c: char| c.is_ascii_control() || "<>[]:/\\|?*\"".contains(c))
        || name.contains(" (modified)")
    {
        return Err(invalid(
            "The preset name contains an invalid character or suffix.",
        ));
    }
    if name.len() > 230 || name.encode_utf16().count() > 150 {
        return Err(invalid("The preset name is too long."));
    }
    let device = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    if matches!(
        name,
        "Default Setting" | "Default Printer" | "Default Filament"
    ) || matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || matches!(
            device.as_bytes(),
            [b'C', b'O', b'M', b'0'..=b'9'] | [b'L', b'P', b'T', b'0'..=b'9']
        )
        || loaded.catalog.name_taken(spec.kind, name)
    {
        return Err(invalid("This preset name is unavailable."));
    }
    Ok(())
}

pub fn preset_name_taken(catalog_json: &str, kind: &str, name: &str) -> Result<bool, SliceError> {
    let spec = spec(kind)?;
    Ok(loaded_catalog(catalog_json)?
        .catalog
        .name_taken(spec.kind, name))
}

/// Preset.cpp:3509-3586 and 785-847: the child keeps its parent if already derived,
/// and saves its differences from that resolved parent plus the kind's variant keys.
pub fn preset_save_as(
    catalog_json: &str,
    kind: &str,
    source: &str,
    name: &str,
    overrides: &ConfigOverrides,
) -> Result<Vec<u8>, SliceError> {
    let spec = spec(kind)?;
    let loaded = loaded_catalog(catalog_json)?;
    check_name(&loaded, &spec, name)?;
    let collection = loaded.collection(spec.kind)?;
    let selected = selected(collection, &spec, source)?;
    let mut edited = draft(&spec, &selected.config, overrides)?;
    let inherits = selected.config.string("inherits");
    let (parent_name, parent) = if selected.system || inherits.is_empty() {
        (selected.name.clone(), selected.config.clone())
    } else {
        let position = loaded
            .catalog
            .selectable_position(spec.kind, &selected.name)
            .ok_or_else(|| invalid(format!("{} preset not found", spec.label)))?;
        let chain = loaded.catalog.chain_positions(position)?;
        let parent = chain[chain.len() - 2];
        (
            loaded.catalog.document(parent).name.clone(),
            load_config(&loaded.catalog, spec.kind, parent)?.0,
        )
    };
    edited.set_string("inherits", parent_name);
    edited.set_string(spec.id, name.to_owned());

    // Config.cpp:1557-1589: scalar strings and vector arrays of strings.
    let mut document = BTreeMap::new();
    for key in edited.diff(&parent)?.into_iter().chain(
        [spec.id, "inherits"]
            .into_iter()
            .chain(spec.variant_keys.iter().copied())
            .map(str::to_owned),
    ) {
        if let Some(value) = edited.0.get(&key) {
            let value = match value {
                RawConfigValue::List(values) => RawConfigValue::List(
                    values
                        .iter()
                        .map(|value| {
                            let text = match value {
                                RawConfigValue::List(points) => points
                                    .iter()
                                    .map(scalar)
                                    .collect::<Result<Vec<_>, _>>()?
                                    .join(","),
                                value => scalar(value)?,
                            };
                            Ok(RawConfigValue::Text(text))
                        })
                        .collect::<Result<Vec<_>, SliceError>>()?,
                ),
                value => RawConfigValue::Text(scalar(value)?),
            };
            document.insert(key, value);
        }
    }
    // PresetBundle.cpp:7987-7991: a system preset's version comes from its vendor index.
    let version = loaded
        .catalog
        .selectable_position(spec.kind, &selected.name)
        .and_then(|position| loaded.catalog.vendor_version(position))
        .filter(|version| !version.is_empty())
        .and_then(crate::project::preset_version::parse)
        .unwrap_or_else(|| selected.version.clone());
    for (key, value) in [
        ("type", spec.type_name),
        ("name", name),
        ("from", "User"),
        ("version", &version),
    ] {
        document.insert(key.to_owned(), RawConfigValue::Text(value.to_owned()));
    }
    serde_json::to_vec(&document).map_err(|error| invalid(error.to_string()))
}

pub fn process_save_as(
    catalog_json: &str,
    source: &str,
    name: &str,
    overrides: &ConfigOverrides,
) -> Result<Vec<u8>, SliceError> {
    preset_save_as(catalog_json, "process", source, name, overrides)
}
