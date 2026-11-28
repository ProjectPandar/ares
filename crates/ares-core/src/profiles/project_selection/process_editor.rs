use std::collections::BTreeMap;

use super::{
    PresetConfig, PresetRecord,
    collection::{Collection, load_config},
    config::scalar,
    loaded::{LoadedCatalog, loaded_catalog},
};
use crate::{ConfigOverrides, ProfileKind, SliceError, project::raw_settings::RawConfigValue};

const KIND: ProfileKind = ProfileKind::Process;
const ID: &str = "print_settings_id";
const VARIANT_KEYS: [&str; 2] = ["print_extruder_id", "print_extruder_variant"];

fn invalid(message: impl Into<String>) -> SliceError {
    SliceError::InvalidInput(message.into())
}

fn selected<'a>(collection: &'a Collection, name: &str) -> Result<&'a PresetRecord, SliceError> {
    collection
        .find(name)
        .map(|at| &collection.records[at])
        .ok_or_else(|| invalid(format!("Process preset {name:?} is not available")))
}

/// The selected Process tab's resolved config (Tab.cpp:7233-7267), independent of any model.
pub fn process_config(catalog_json: &str, name: &str) -> Result<PresetConfig, SliceError> {
    let loaded = loaded_catalog(catalog_json)?;
    Ok(selected(loaded.collection(KIND)?, name)?.config.clone())
}

fn draft(original: &PresetConfig, overrides: &ConfigOverrides) -> Result<PresetConfig, SliceError> {
    let mut edited = original.clone();
    for (key, value) in overrides.raw_entries() {
        if !original.0.contains_key(key)
            || matches!(key.as_str(), ID | "inherits")
            || VARIANT_KEYS.contains(&key.as_str())
        {
            return Err(invalid(format!("{key} is not an editable Process option")));
        }
        edited.0.insert(key.clone(), value);
    }
    Ok(edited)
}

/// Preset.cpp:4072-4079: compare the edited copy to its selected reference by option value.
pub fn process_dirty_options(
    catalog_json: &str,
    name: &str,
    overrides: &ConfigOverrides,
) -> Result<Vec<String>, SliceError> {
    let original = process_config(catalog_json, name)?;
    original.diff(&draft(&original, overrides)?)
}

fn check_name(loaded: &LoadedCatalog, name: &str) -> Result<(), SliceError> {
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
        || loaded.catalog.process_name_taken(name)
    {
        return Err(invalid("This preset name is unavailable."));
    }
    Ok(())
}

/// Preset.cpp:3509-3586 and 785-847: the child keeps its parent if already derived,
/// and saves its differences from that resolved parent plus the process variant keys.
pub fn process_save_as(
    catalog_json: &str,
    source: &str,
    name: &str,
    overrides: &ConfigOverrides,
) -> Result<Vec<u8>, SliceError> {
    let loaded = loaded_catalog(catalog_json)?;
    check_name(&loaded, name)?;
    let collection = loaded.collection(KIND)?;
    let selected = selected(collection, source)?;
    let mut edited = draft(&selected.config, overrides)?;
    let inherits = selected.config.string("inherits");
    let (parent_name, parent) = if selected.system || inherits.is_empty() {
        (selected.name.clone(), selected.config.clone())
    } else {
        let position = loaded
            .catalog
            .selectable_position(KIND, &selected.name)
            .ok_or_else(|| invalid("Process preset not found"))?;
        let chain = loaded.catalog.chain_positions(position)?;
        let parent = chain[chain.len() - 2];
        (
            loaded.catalog.document(parent).name.clone(),
            load_config(&loaded.catalog, KIND, parent)?.0,
        )
    };
    edited.set_string("inherits", parent_name);
    edited.set_string(ID, name.to_owned());

    // Config.cpp:1557-1589: scalar strings and vector arrays of strings.
    let mut document = BTreeMap::new();
    for key in edited.diff(&parent)?.into_iter().chain(
        [ID, "inherits"]
            .into_iter()
            .chain(VARIANT_KEYS)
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
        .selectable_position(KIND, &selected.name)
        .and_then(|position| loaded.catalog.vendor_version(position))
        .filter(|version| !version.is_empty())
        .and_then(crate::project::preset_version::parse)
        .unwrap_or_else(|| selected.version.clone());
    for (key, value) in [
        ("type", "process"),
        ("name", name),
        ("from", "User"),
        ("version", &version),
    ] {
        document.insert(key.to_owned(), RawConfigValue::Text(value.to_owned()));
    }
    serde_json::to_vec(&document).map_err(|error| invalid(error.to_string()))
}
