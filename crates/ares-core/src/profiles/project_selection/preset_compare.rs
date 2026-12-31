//! Compare presets (`DiffPresetDialog::update_tree`, `UnsavedChangesDialog.cpp:2404-2526`).

use serde::Serialize;

use super::{
    PresetChangeRow, PresetConfig, PresetRef,
    loaded::loaded_catalog,
    preset_compare_order::{FILAMENT_ORDER, PRINTER_ORDER, PROCESS_ORDER},
    preset_editor::{draft, spec},
    preset_transfer::HIDDEN,
};
use crate::{ConfigOverrides, ProfileKind, SliceError, project::raw_settings::RawConfigValue};

pub const MISSING_PRESET_MESSAGE: &str = "One of the presets does not exist";
pub const DIFFERENT_TECHNOLOGY_MESSAGE: &str = "Compared presets has different printer technology";

#[derive(Clone, Debug, Serialize)]
pub struct PresetCompare {
    pub rows: Vec<PresetChangeRow>,
    pub message: Option<String>,
    pub different: bool,
}

#[derive(Clone, Copy)]
pub struct PresetCompareEdit<'a> {
    pub name: &'a str,
    pub edits: &'a ConfigOverrides,
}

fn pure_key(key: &str) -> &str {
    key.split_once('#').map_or(key, |(base, _)| base)
}

fn order_of(kind: ProfileKind, key: &str) -> Option<usize> {
    let order = match kind {
        ProfileKind::Process => PROCESS_ORDER,
        ProfileKind::Filament => FILAMENT_ORDER,
        ProfileKind::Machine => PRINTER_ORDER,
    };
    order.iter().position(|entry| *entry == key)
}

fn technology(config: &PresetConfig) -> String {
    config
        .0
        .get("printer_technology")
        .and_then(RawConfigValue::token)
        .unwrap_or_else(|| "FFF".to_owned())
}

fn list_len(config: &PresetConfig, key: &str) -> usize {
    match config.0.get(key) {
        Some(RawConfigValue::List(values)) => values.len(),
        Some(RawConfigValue::Text(text)) => {
            text.split(';').filter(|value| !value.is_empty()).count()
        }
        _ => 0,
    }
}

fn missing() -> PresetCompare {
    PresetCompare {
        rows: Vec::new(),
        message: Some(MISSING_PRESET_MESSAGE.to_owned()),
        different: false,
    }
}

/// Compare the left and right preset of one type as the Compare presets tree does.
pub fn preset_compare(
    catalog_json: &str,
    left: PresetRef<'_>,
    right: PresetRef<'_>,
    edited: Option<PresetCompareEdit<'_>>,
) -> Result<PresetCompare, SliceError> {
    let kind = spec(left.kind)?;
    let loaded = loaded_catalog(catalog_json)?;
    let collection = loaded.collection(kind.kind)?;
    let Some(left_at) = collection.find(left.name) else {
        return Ok(missing());
    };
    let Some(right_at) = collection.find(right.name) else {
        return Ok(missing());
    };
    let left_stored = &collection.records[left_at].config;
    let right_stored = &collection.records[right_at].config;
    let mut left_draft = None;
    let mut right_draft = None;
    if let Some(edit) = edited {
        if left.name == edit.name {
            left_draft = Some(draft(&kind, left_stored, edit.edits, None)?.0);
        }
        if right.name == edit.name {
            right_draft = Some(draft(&kind, right_stored, edit.edits, None)?.0);
        }
    }
    let left_config = left_draft.as_ref().unwrap_or(left_stored);
    let right_config = right_draft.as_ref().unwrap_or(right_stored);
    let left_tech = technology(left_config);
    let right_tech = technology(right_config);
    if left_tech != right_tech {
        return Ok(PresetCompare {
            rows: Vec::new(),
            message: Some(DIFFERENT_TECHNOLOGY_MESSAGE.to_owned()),
            different: false,
        });
    }

    // DiffPresetDialog::update_tree: deep for printer/filament/SLA material, shallow for print.
    let deep = kind.kind != ProfileKind::Process;
    let left_colours = list_len(left_config, "extruder_colour");
    let right_colours = list_len(right_config, "extruder_colour");
    let mut rows = Vec::new();
    if kind.kind == ProfileKind::Machine && left_tech == "FFF" && left_colours != right_colours {
        rows.push(PresetChangeRow {
            key: "extruders_count".to_owned(),
            old: Some(RawConfigValue::Text(left_colours.to_string())),
            new: Some(RawConfigValue::Text(right_colours.to_string())),
            variant: None,
        });
    }
    let dirty = if kind.kind == ProfileKind::Machine
        && left_tech == "FFF"
        && left_colours < right_colours
    {
        left_config.dirty_options_deep(right_config, deep)?
    } else {
        right_config.dirty_options_deep(left_config, deep)?
    };
    let different = !dirty.is_empty();
    let mut compared = Vec::new();
    for key in dirty {
        let base = pure_key(&key);
        if base == "extruders_count" || HIDDEN.contains(&base) {
            continue;
        }
        let Some(order) = order_of(kind.kind, base) else {
            continue;
        };
        compared.push((
            order,
            PresetChangeRow {
                old: left_config.0.get(base).cloned(),
                new: right_config.0.get(base).cloned(),
                key,
                variant: None,
            },
        ));
    }
    compared.sort_by_key(|(order, _)| *order);
    rows.extend(compared.into_iter().map(|(_, row)| row));
    Ok(PresetCompare {
        rows,
        message: None,
        different,
    })
}

/// Names the Compare presets boxes list for one type (the collection's visible presets).
pub fn preset_names(catalog_json: &str, kind: &str) -> Result<Vec<String>, SliceError> {
    let kind = spec(kind)?;
    let loaded = loaded_catalog(catalog_json)?;
    let collection = loaded.collection(kind.kind)?;
    Ok(collection
        .records
        .iter()
        .filter(|record| record.visible)
        .map(|record| record.name.clone())
        .collect())
}
