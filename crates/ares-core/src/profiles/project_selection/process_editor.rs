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

/// `add_process_columns_for_new_tools` (`ParameterUtils.cpp:97-142`, v2.5.5): give a per-tool
/// process a column per variant for each printer tool it has none for, copied from tool 1's
/// column of that variant (or the first column when that variant has none).
pub fn add_process_columns_for_new_tools(
    process: &mut PresetConfig,
    printer: &PresetConfig,
) -> Result<bool, SliceError> {
    let process = &mut process.0;
    let printer = &printer.0;
    let ids = super::super::project_refresh::preset::strings(process, "print_extruder_id");
    let variants =
        super::super::project_refresh::preset::strings(process, "print_extruder_variant");
    let tools = super::super::project_refresh::preset::strings(printer, "extruder_variant_list");
    if ids.len() < 2 || ids.len() != variants.len() || tools.is_empty() {
        return Ok(false);
    }
    let columns = ids.len();
    let mut new_ids = ids.clone();
    let mut new_variants = variants.clone();
    let mut sources = Vec::new();
    for (index, tool) in tools.iter().enumerate() {
        let tool_id = index + 1;
        if ids
            .iter()
            .any(|id| id.parse::<i32>().ok() == Some(tool_id as i32))
        {
            continue;
        }
        for variant in tool
            .split(',')
            .map(str::trim)
            .filter(|variant| !variant.is_empty())
        {
            let source = (0..columns)
                .find(|&column| ids[column] == "1" && variants[column] == variant)
                .unwrap_or(0);
            new_ids.push(tool_id.to_string());
            new_variants.push(variant.to_owned());
            sources.push(source);
        }
    }
    if sources.is_empty() {
        return Ok(false);
    }
    let id_item = process
        .get("print_extruder_id")
        .and_then(|value| value.element(0))
        .cloned()
        .unwrap_or_else(|| RawConfigValue::Text("1".to_owned()));
    let make_id = |value: &str| match id_item {
        RawConfigValue::Number(_) => value
            .parse::<i64>()
            .map(|number| RawConfigValue::Number(number.into()))
            .unwrap_or_else(|_| RawConfigValue::Text(value.to_owned())),
        _ => RawConfigValue::Text(value.to_owned()),
    };
    process.insert(
        "print_extruder_id".to_owned(),
        RawConfigValue::List(new_ids.iter().map(|id| make_id(id)).collect()),
    );
    process.insert(
        "print_extruder_variant".to_owned(),
        RawConfigValue::List(new_variants.into_iter().map(RawConfigValue::Text).collect()),
    );
    for &key in crate::options::registry::print_options_with_variant() {
        if matches!(key, "print_extruder_id" | "print_extruder_variant") {
            continue;
        }
        let Some(RawConfigValue::List(values)) = process.get(key) else {
            continue;
        };
        if values.len() != columns {
            continue;
        }
        let mut updated = values.clone();
        for &source in &sources {
            let value = values
                .get(source)
                .cloned()
                .unwrap_or_else(|| values[0].clone());
            updated.push(value);
        }
        process.insert(key.to_owned(), RawConfigValue::List(updated));
    }
    Ok(true)
}
