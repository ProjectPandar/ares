use serde::{Deserialize, Serialize};

use super::{
    PresetConfig,
    collection::load_config,
    config::{scalar, typed},
    loaded::loaded_catalog,
    preset_editor::{PresetRef, draft, invalid, selected, spec},
    preset_name::require_valid_name,
};
use crate::{
    ConfigOverrides, ProfileKind, SliceError,
    profiles::catalog::Catalog,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct PresetSaveOptions {
    #[serde(default)]
    pub overwrite: bool,
    #[serde(default)]
    pub detach: bool,
    #[serde(default)]
    pub save_to_project: bool,
    #[serde(default)]
    pub active_printer: Option<String>,
    #[serde(default)]
    pub active_process: Option<String>,
    #[serde(default)]
    pub installed_filaments: Vec<String>,
    #[serde(default)]
    pub extruders_count: Option<i32>,
}

fn document_value(key: &str, value: &RawConfigValue) -> Result<RawConfigValue, SliceError> {
    let scalar_text = |value: &RawConfigValue| -> Result<String, SliceError> {
        let text = scalar(value)?;
        if key == "thumbnails" {
            return Ok(text
                .split(',')
                .map(str::trim)
                .collect::<Vec<_>>()
                .join(", "));
        }
        if crate::options::registry::option_definition(key)
            .is_some_and(|definition| definition.kind == crate::OptionValueKind::Point)
        {
            Ok(text.replace('x', ","))
        } else {
            Ok(text)
        }
    };
    Ok(match value {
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
        value => RawConfigValue::Text(scalar_text(value)?),
    })
}

fn element_same(
    key: &str,
    left: &RawConfigValue,
    right: &RawConfigValue,
) -> Result<bool, SliceError> {
    let left = RawConfigValue::List(vec![left.clone()]);
    let right = RawConfigValue::List(vec![right.clone()]);
    Ok(typed(key, &left)?.same(&typed(key, &right)?))
}

fn variant_stride(kind: ProfileKind, key: &str) -> Option<usize> {
    use crate::options::registry::{
        filament_options_with_variant, print_options_with_variant, printer_options_with_variant_1,
        printer_options_with_variant_2,
    };
    match kind {
        ProfileKind::Process if print_options_with_variant().contains(&key) => Some(1),
        ProfileKind::Filament if filament_options_with_variant().contains(&key) => Some(1),
        ProfileKind::Machine if printer_options_with_variant_1().contains(&key) => Some(1),
        ProfileKind::Machine if printer_options_with_variant_2().contains(&key) => Some(2),
        _ => None,
    }
}

fn saved_value(
    kind: ProfileKind,
    key: &str,
    value: &RawConfigValue,
    parent: Option<&RawConfigValue>,
) -> Result<RawConfigValue, SliceError> {
    let nullable = crate::options::registry::option_accepts_nil(key);
    let definition = crate::options::registry::option_definition(key);
    let vector =
        definition.is_some_and(|def| crate::options::json_deserialize::is_vector(def.kind));
    let override_key =
        crate::profiles::project_refresh::keys::is_filament_extruder_override_key(key);
    if !nullable || !vector || override_key {
        return document_value(key, value);
    }
    let Some(stride) = variant_stride(kind, key) else {
        return document_value(key, value);
    };
    let (RawConfigValue::List(values), Some(RawConfigValue::List(inherits))) = (value, parent)
    else {
        return document_value(key, value);
    };
    if values.len() <= 1 {
        return document_value(key, value);
    }
    let mut output = values.clone();
    let overlap = values.len().min(inherits.len());
    for start in (0..overlap).step_by(stride) {
        let end = (start + stride).min(overlap);
        let mut same = true;
        for index in start..end {
            if !element_same(key, &values[index], &inherits[index])? {
                same = false;
                break;
            }
        }
        if same {
            for item in output.iter_mut().take(end).skip(start) {
                *item = RawConfigValue::Text("nil".to_owned());
            }
        }
    }
    document_value(key, &RawConfigValue::List(output))
}

fn empty_strings(value: Option<&RawConfigValue>) -> bool {
    match value {
        None => true,
        Some(RawConfigValue::List(values)) => values.is_empty(),
        Some(RawConfigValue::Text(text)) => text.is_empty(),
        _ => false,
    }
}

pub(in crate::profiles) struct SavedDocument<'a> {
    pub(in crate::profiles) kind: ProfileKind,
    pub(in crate::profiles) edited: &'a PresetConfig,
    pub(in crate::profiles) parent: Option<(&'a str, &'a PresetConfig)>,
    pub(in crate::profiles) name: &'a str,
    pub(in crate::profiles) from: &'a str,
    pub(in crate::profiles) version: &'a str,
    pub(in crate::profiles) filament_id: &'a str,
}

pub(in crate::profiles) fn saved_document_bytes(
    request: SavedDocument<'_>,
) -> Result<Vec<u8>, SliceError> {
    let SavedDocument {
        kind,
        edited,
        parent,
        name,
        from,
        version,
        filament_id,
    } = request;
    let spec = spec(match kind {
        ProfileKind::Process => "process",
        ProfileKind::Filament => "filament",
        ProfileKind::Machine => "machine",
    })?;
    let mut raw = ProjectSettingsRaw::default();
    if let Some((parent_name, parent)) = parent {
        let mut keys = edited.diff(parent)?;
        for key in [spec.id, "inherits"]
            .into_iter()
            .chain(spec.variant_keys.iter().copied())
        {
            if !keys.iter().any(|entry| entry == key) {
                keys.push(key.to_owned());
            }
        }
        for key in keys {
            if key == "inherits" {
                raw.insert(key, RawConfigValue::Text(parent_name.to_owned()));
                continue;
            }
            let Some(value) = edited.0.get(&key) else {
                continue;
            };
            raw.insert(
                key.clone(),
                saved_value(spec.kind, &key, value, parent.0.get(&key))?,
            );
        }
    } else {
        for (key, value) in edited.0.entries() {
            raw.insert(key.clone(), document_value(key, value)?);
        }
        if spec.kind == ProfileKind::Filament && !filament_id.is_empty() {
            raw.insert(
                "filament_id".to_owned(),
                RawConfigValue::Text(filament_id.to_owned()),
            );
        }
    }
    crate::project::write_preset_document(&raw, name, from, version)
}

/// The browser fallback for a preset whose stored file bytes are absent:
/// `Preset::save(parent)` (`Preset.cpp:765-838`) with the catalog's resolved
/// config and parent.
pub(in crate::profiles) fn preset_export_document(
    catalog: &Catalog,
    position: usize,
) -> Result<Vec<u8>, SliceError> {
    let document = catalog.document(position);
    let kind = ProfileKind::parse(&document.kind)?;
    let name = document.name.clone();
    let inherits = document
        .inherits
        .as_deref()
        .is_some_and(|value| !value.is_empty());
    let chain = catalog.chain_positions(position)?;
    let parent_position = inherits
        .then(|| chain.len().checked_sub(2).map(|index| chain[index]))
        .flatten();
    let parent = parent_position
        .map(|parent| {
            let (config, _) = load_config(catalog, kind, parent)?;
            let name = catalog.document(parent).name.clone();
            Ok::<_, SliceError>((name, config))
        })
        .transpose()?;
    let (mut edited, filament_id) = load_config(catalog, kind, position)?;
    edited.set_string(super::collection::identity(kind), name.clone());
    let version = document
        .fields
        .get("version")
        .and_then(RawConfigValue::token)
        .and_then(|version| crate::project::preset_version::parse(&version))
        .unwrap_or_else(|| "0.0.0.0".to_owned());
    let filament_id = if kind == ProfileKind::Filament && !inherits {
        filament_id
    } else {
        String::new()
    };
    saved_document_bytes(SavedDocument {
        kind,
        edited: &edited,
        parent: parent
            .as_ref()
            .map(|(parent_name, config)| (parent_name.as_str(), config)),
        name: &name,
        from: "User",
        version: &version,
        filament_id: &filament_id,
    })
}

/// `Preset.cpp:3496-3650` `save_current_preset` and `:765-838` `Preset::save`.
pub fn preset_save_as_with_options(
    catalog_json: &str,
    source: PresetRef<'_>,
    name: &str,
    overrides: &ConfigOverrides,
    options: &PresetSaveOptions,
) -> Result<Vec<u8>, SliceError> {
    let PresetRef { kind, name: source } = source;
    let spec = spec(kind)?;
    let loaded = loaded_catalog(catalog_json)?;
    let context = super::PresetNameContext {
        printer: options.active_printer.clone(),
        process: options.active_process.clone(),
        installed: options.installed_filaments.clone(),
    };
    require_valid_name(
        &loaded,
        &spec,
        name,
        source,
        (options.overwrite, Some(&context)),
    )?;
    let collection = loaded.collection(spec.kind)?;
    let selected = selected(collection, &spec, source)?;
    let (mut edited, _count) = draft(&spec, &selected.config, overrides, options.extruders_count)?;
    let existing = loaded
        .catalog
        .existing_preset(spec.kind, name, Some(&context));
    if existing.is_some() && !options.overwrite {
        return Err(invalid("This preset name is unavailable."));
    }
    let save_to_project = existing.map_or(options.save_to_project, |(_, project, _)| project);
    let overwrite_self = existing.is_some() && name == source && !selected.system;
    let inherits = selected.config.string("inherits");
    let (parent_name, parent) = if options.detach {
        (String::new(), None)
    } else if overwrite_self {
        if inherits.is_empty() {
            (String::new(), None)
        } else {
            let position = loaded
                .catalog
                .selectable_position(spec.kind, &selected.name)
                .ok_or_else(|| invalid(format!("{} preset not found", spec.label)))?;
            let chain = loaded.catalog.chain_positions(position)?;
            let parent = chain[chain.len() - 2];
            (
                loaded.catalog.document(parent).name.clone(),
                Some(load_config(&loaded.catalog, spec.kind, parent)?.0),
            )
        }
    } else if selected.system || inherits.is_empty() {
        (selected.name.clone(), Some(selected.config.clone()))
    } else {
        let position = loaded
            .catalog
            .selectable_position(spec.kind, &selected.name)
            .ok_or_else(|| invalid(format!("{} preset not found", spec.label)))?;
        let chain = loaded.catalog.chain_positions(position)?;
        let parent = chain[chain.len() - 2];
        (
            loaded.catalog.document(parent).name.clone(),
            Some(load_config(&loaded.catalog, spec.kind, parent)?.0),
        )
    };
    if spec.kind == ProfileKind::Filament
        && selected.system
        && (!existing.is_some() || name != source)
        && empty_strings(edited.0.get("compatible_printers"))
        && let Some(printer) = &options.active_printer
    {
        edited.0.insert(
            "compatible_printers".to_owned(),
            RawConfigValue::List(vec![RawConfigValue::Text(printer.clone())]),
        );
    }
    let (parent_name, parent) = if parent_name == name {
        (String::new(), None)
    } else {
        (parent_name, parent)
    };
    edited.set_string("inherits", parent_name.clone());
    edited.set_string(spec.id, name.to_owned());
    let version = loaded
        .catalog
        .selectable_position(spec.kind, &selected.name)
        .and_then(|position| loaded.catalog.vendor_version(position))
        .filter(|version| !version.is_empty())
        .and_then(crate::project::preset_version::parse)
        .unwrap_or_else(|| selected.version.clone());
    let from = if save_to_project { "project" } else { "User" };
    saved_document_bytes(SavedDocument {
        kind: spec.kind,
        edited: &edited,
        parent: parent.as_ref().map(|parent| (parent_name.as_str(), parent)),
        name,
        from,
        version: &version,
        filament_id: &selected.filament_id,
    })
}

pub fn preset_save_as(
    catalog_json: &str,
    kind: &str,
    source: &str,
    name: &str,
    overrides: &ConfigOverrides,
) -> Result<Vec<u8>, SliceError> {
    preset_save_as_with_options(
        catalog_json,
        PresetRef { kind, name: source },
        name,
        overrides,
        &PresetSaveOptions::default(),
    )
}

pub fn process_save_as(
    catalog_json: &str,
    source: &str,
    name: &str,
    overrides: &ConfigOverrides,
) -> Result<Vec<u8>, SliceError> {
    preset_save_as(catalog_json, "process", source, name, overrides)
}

pub fn process_save_as_with_options(
    catalog_json: &str,
    source: &str,
    name: &str,
    overrides: &ConfigOverrides,
    options: &PresetSaveOptions,
) -> Result<Vec<u8>, SliceError> {
    preset_save_as_with_options(
        catalog_json,
        PresetRef {
            kind: "process",
            name: source,
        },
        name,
        overrides,
        options,
    )
}
