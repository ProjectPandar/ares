//! `PublishSettings.cpp:48-222`: filament variant columns and normalization.

use crate::PublishedMaterialEntry;

use super::keys::{is_mixed_key, publish_key_index};
use super::{ConfigMap, integers, publish_base_key, strings};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PublishResolvedColumn {
    pub file_column: Option<usize>,
    pub exact: bool,
    pub required_variant: String,
    pub used_variant: String,
}

pub fn publish_filament_columns_from_index(self_index: &[i64], slot: usize) -> Vec<usize> {
    self_index
        .iter()
        .enumerate()
        .filter(|(_, index)| **index == slot as i64 + 1)
        .map(|(column, _)| column)
        .collect()
}

pub(crate) fn columns_from_config_raw(config: &ConfigMap, slot: usize) -> Vec<usize> {
    if config.contains_key("filament_self_index") {
        return publish_filament_columns_from_index(&integers(config, "filament_self_index"), slot);
    }
    let variants = strings(config, "filament_extruder_variant");
    if slot < variants.len() {
        vec![slot]
    } else {
        Vec::new()
    }
}

pub fn publish_filament_columns(self_index: &[i64], slot: usize) -> Vec<usize> {
    publish_filament_columns_from_index(self_index, slot)
}

pub(crate) fn local_to_file_raw(config: &ConfigMap, slot: usize, local: usize) -> Option<usize> {
    columns_from_config_raw(config, slot).get(local).copied()
}

pub(crate) fn match_variant_raw(
    config: &ConfigMap,
    slot: Option<usize>,
    variant: &str,
) -> Option<usize> {
    if !config.contains_key("filament_extruder_variant") {
        return None;
    }
    let variants = strings(config, "filament_extruder_variant");
    if let Some(slot) = slot {
        return columns_from_config_raw(config, slot)
            .into_iter()
            .find(|column| variants.get(*column).is_some_and(|value| value == variant));
    }
    variants.iter().position(|value| value == variant)
}

fn extruder_type_token(value: &str) -> String {
    match value {
        "0" | "Direct Drive" => "Direct Drive".to_owned(),
        "1" | "Bowden" => "Bowden".to_owned(),
        other => other.to_owned(),
    }
}

fn nozzle_volume_token(value: &str) -> String {
    match value {
        "0" | "Standard" | "Hybrid" => "Standard".to_owned(),
        "1" | "High Flow" => "High Flow".to_owned(),
        "2" | "TPU High Flow" => "TPU High Flow".to_owned(),
        "3" | "E3D High Flow" => "E3D High Flow".to_owned(),
        "4" | "Extra High Flow" => "Extra High Flow".to_owned(),
        other => other.to_owned(),
    }
}

fn variant_string(extruder_type: &str, nozzle: &str) -> Option<String> {
    let extruder = extruder_type_token(extruder_type);
    if !matches!(extruder.as_str(), "Direct Drive" | "Bowden") {
        return None;
    }
    let nozzle = nozzle_volume_token(nozzle);
    if !matches!(
        nozzle.as_str(),
        "Standard" | "High Flow" | "TPU High Flow" | "E3D High Flow" | "Extra High Flow"
    ) {
        return None;
    }
    Some(format!("{extruder} {nozzle}"))
}

pub(crate) fn resolved_column_raw(config: &ConfigMap, slot: usize) -> PublishResolvedColumn {
    let mut out = PublishResolvedColumn::default();
    let columns = columns_from_config_raw(config, slot);
    let Some(&first) = columns.first() else {
        return out;
    };
    out.file_column = Some(first);
    let variants = strings(config, "filament_extruder_variant");
    if let Some(used) = variants.get(first) {
        out.used_variant = used.clone();
    }
    if !config.contains_key("extruder_type") || !config.contains_key("nozzle_volume_type") {
        return out;
    }
    let extruder_types = strings(config, "extruder_type");
    let nozzle_volumes = strings(config, "nozzle_volume_type");
    let filament_map = integers(config, "filament_map");
    let extruder = if !filament_map.is_empty() && slot < filament_map.len() {
        filament_map[slot]
    } else {
        1
    };
    if extruder < 1
        || extruder as usize > extruder_types.len()
        || extruder as usize > nozzle_volumes.len()
    {
        return out;
    }
    let mut filament_nozzle = "Standard".to_owned();
    let colours = strings(config, "filament_colour");
    let diameters = strings(config, "filament_diameter");
    let filament_count = if !colours.is_empty() {
        colours.len()
    } else {
        diameters.len()
    };
    let volumes = if config.contains_key("filament_volume_map") {
        integers(config, "filament_volume_map")
    } else {
        Vec::new()
    };
    if !volumes.is_empty()
        && filament_count > 0
        && volumes.len() == filament_count
        && slot < filament_count
    {
        filament_nozzle = nozzle_volume_token(&volumes[slot].to_string());
    }
    let printer_nozzle = nozzle_volume_token(&nozzle_volumes[extruder as usize - 1]);
    let nozzle = if printer_nozzle == "Hybrid" {
        filament_nozzle
    } else {
        printer_nozzle
    };
    let Some(required) = variant_string(&extruder_types[extruder as usize - 1], &nozzle) else {
        return out;
    };
    out.required_variant = required.clone();
    if let Some(exact) = match_variant_raw(config, Some(slot), &required) {
        out.file_column = Some(exact);
        out.exact = true;
        out.used_variant = required;
    }
    out
}

pub(crate) fn normalize_material_entries_raw(
    entries: &mut [PublishedMaterialEntry],
    uncompacted: &ConfigMap,
    notices: &mut Vec<String>,
) {
    for entry in entries.iter_mut() {
        if entry.slot < 0 || entry.full {
            continue;
        }
        if entry
            .keys
            .iter()
            .any(|key| is_mixed_key(publish_base_key(key)))
        {
            continue;
        }
        let resolved = resolved_column_raw(uncompacted, entry.slot as usize);
        let columns = columns_from_config_raw(uncompacted, entry.slot as usize);
        if columns.is_empty() {
            continue;
        }
        if !resolved.exact {
            let has_variant_key = entry.keys.iter().any(|key| {
                let base = publish_base_key(key);
                crate::filament_options_with_variant().contains(&base)
            });
            if has_variant_key
                && let Some(column) = resolved.file_column
                && let Some(used) = columns
                    .iter()
                    .find(|candidate| **candidate == column)
                    .and_then(|_| Some(resolved.used_variant.as_str()))
            {
                notices.push(format!(
                    "Slot {}: the printer needs the \"{}\" variant, which the filament does not define. Publishing the values printed with \"{}\".",
                    entry.slot + 1,
                    resolved.required_variant,
                    used
                ));
            }
        }
        let mut keys = Vec::with_capacity(entry.keys.len());
        let mut seen = std::collections::BTreeSet::new();
        for key in &entry.keys {
            let base = publish_base_key(key);
            let mut normalized = key.clone();
            if crate::filament_options_with_variant().contains(&base) {
                if let Some(column) = publish_key_index(key) {
                    if !columns.contains(&column) {
                        continue;
                    }
                } else if let Some(column) = resolved.file_column {
                    normalized = format!("{base}#{column}");
                }
            }
            if seen.insert(normalized.clone()) {
                keys.push(normalized);
            }
        }
        entry.keys = keys;
    }
}
