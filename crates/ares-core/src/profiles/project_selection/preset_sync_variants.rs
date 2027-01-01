//! `Tab::sync_excluder` (`Tab.cpp:9410-9564`): copy modified variant slices between the
//! columns of the active extruder/variant switch.

use serde::Serialize;

use super::{
    PresetConfig, PresetRef,
    preset_editor::spec,
    preset_transfer::{edited_config, has_variant_option},
};
use crate::{ConfigOverrides, SliceError, project::raw_settings::RawConfigValue};

#[derive(Clone, Debug, Serialize)]
pub struct SyncVariantRow {
    pub option: String,
    pub label_path: String,
    pub source: String,
    pub target_variant: usize,
    pub target: String,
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

pub fn preset_sync_variant_rows(
    catalog_json: &str,
    source: PresetRef<'_>,
    overrides: &ConfigOverrides,
    source_variant: usize,
    target_variants: &[usize],
) -> Result<Vec<SyncVariantRow>, SliceError> {
    let kind = spec(source.kind)?;
    let (original, edited) = edited_config(catalog_json, source, overrides)?;
    let mut rows = Vec::new();
    for key in edited.dirty_options_deep(&original, true)? {
        let base = key.split_once('#').map_or(key.as_str(), |(base, _)| base);
        if !has_variant_option(kind.kind, base) {
            continue;
        }
        let values = values(&edited, base);
        let Some(source_value) = values.get(source_variant) else {
            continue;
        };
        for &target_variant in target_variants {
            if target_variant == source_variant {
                continue;
            }
            let Some(target_value) = values.get(target_variant) else {
                continue;
            };
            if target_value != source_value {
                rows.push(SyncVariantRow {
                    option: base.to_owned(),
                    label_path: base.to_owned(),
                    source: source_value.clone(),
                    target_variant,
                    target: target_value.clone(),
                });
            }
        }
    }
    Ok(rows)
}

pub fn preset_sync_variant_apply(
    catalog_json: &str,
    source: PresetRef<'_>,
    overrides: &ConfigOverrides,
    source_variant: usize,
    ticked: &[(String, usize)],
) -> Result<PresetConfig, SliceError> {
    let (_, mut edited) = edited_config(catalog_json, source, overrides)?;
    for (option, target_variant) in ticked {
        let Some(RawConfigValue::List(items)) = edited.0.get_mut(option) else {
            continue;
        };
        let Some(source_value) = items.get(source_variant).cloned() else {
            continue;
        };
        if let Some(target) = items.get_mut(*target_variant) {
            *target = source_value;
        }
    }
    Ok(edited)
}
