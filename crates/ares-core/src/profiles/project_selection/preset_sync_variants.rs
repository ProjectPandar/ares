//! `Tab::sync_excluder` (`Tab.cpp:9410-9564`): copy modified variant slices between the
//! columns of the active extruder/variant switch.

use std::collections::BTreeSet;

use serde::Serialize;

use super::{
    PresetConfig, PresetRef,
    preset_editor::spec,
    preset_transfer::{edited_config, has_variant_option},
};
use crate::{ConfigOverrides, SliceError, project::raw_settings::RawConfigValue};

/// One option of the sync window: its value in every column, `None` where the column has no position.
#[derive(Clone, Debug, Serialize)]
pub struct SyncVariantRow {
    pub option: String,
    pub values: Vec<Option<String>>,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub struct SyncColumn {
    pub title: String,
    pub name: String,
    pub slot: usize,
}

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
pub struct SyncColumns {
    pub columns: Vec<SyncColumn>,
    pub source: usize,
    pub toolheads: bool,
}

fn values(config: &PresetConfig, key: &str) -> Vec<String> {
    match config.0.get(key) {
        Some(RawConfigValue::List(items)) => items
            .iter()
            .map(|item| item.token().unwrap_or_default())
            .collect(),
        _ => Vec::new(),
    }
}

fn value_at(values: &[String], slot: usize) -> Option<String> {
    values.get(slot).or_else(|| values.first()).cloned()
}

pub fn preset_sync_variant_rows(
    catalog_json: &str,
    source: PresetRef<'_>,
    overrides: &ConfigOverrides,
    page_options: &[&str],
    columns: &SyncColumns,
) -> Result<Vec<SyncVariantRow>, SliceError> {
    let kind = spec(source.kind)?;
    let (original, edited) = edited_config(catalog_json, source, overrides)?;
    let source_slot = columns
        .columns
        .get(columns.source)
        .ok_or_else(|| SliceError::InvalidInput("missing sync source column".to_owned()))?
        .slot;
    let mut dirty = BTreeSet::new();
    for key in edited.dirty_options_deep(&original, true)? {
        let Some((base, index)) = key.split_once('#') else {
            continue;
        };
        if index.parse::<usize>().ok() == Some(source_slot)
            && page_options.contains(&base)
            && has_variant_option(kind.kind, base)
        {
            dirty.insert(base.to_owned());
        }
    }
    let mut rows = Vec::new();
    for option in page_options {
        if !dirty.contains(*option) {
            continue;
        }
        let option_values = values(&edited, option);
        let Some(source_value) = value_at(&option_values, source_slot) else {
            continue;
        };
        let row_values: Vec<Option<String>> = columns
            .columns
            .iter()
            .map(|column| value_at(&option_values, column.slot))
            .collect();
        let differs = row_values.iter().enumerate().any(|(index, value)| {
            index != columns.source && value.as_deref() != Some(source_value.as_str())
        });
        if differs {
            rows.push(SyncVariantRow {
                option: (*option).to_owned(),
                values: row_values,
            });
        }
    }
    Ok(rows)
}

pub fn preset_sync_variant_apply(
    catalog_json: &str,
    source: PresetRef<'_>,
    overrides: &ConfigOverrides,
    columns: &SyncColumns,
    ticked: &[(String, usize)],
) -> Result<PresetConfig, SliceError> {
    let (_, mut edited) = edited_config(catalog_json, source, overrides)?;
    let source_slot = columns
        .columns
        .get(columns.source)
        .ok_or_else(|| SliceError::InvalidInput("missing sync source column".to_owned()))?
        .slot;
    for (option, target_slot) in ticked {
        let Some(RawConfigValue::List(items)) = edited.0.get_mut(option) else {
            continue;
        };
        let Some(first) = items.first().cloned() else {
            continue;
        };
        let source_value = items.get(source_slot).cloned().unwrap_or(first.clone());
        while items.len() <= *target_slot {
            items.push(first.clone());
        }
        items[*target_slot] = source_value;
    }
    Ok(edited)
}
