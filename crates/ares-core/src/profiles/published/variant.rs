//! `PublishSettings.cpp:48-222`: filament variant columns and normalization.

use crate::PublishedMaterialEntry;
use crate::options::{ExtruderType, NozzleVolumeType, canonical_variant};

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

pub(super) fn parse_extruder_type(token: &str) -> Option<ExtruderType> {
    match token {
        "0" | "Direct Drive" => Some(ExtruderType::DirectDrive),
        "1" | "Bowden" => Some(ExtruderType::Bowden),
        _ => None,
    }
}

pub(super) fn parse_nozzle_volume(token: &str) -> Option<NozzleVolumeType> {
    match token {
        "0" | "Standard" => Some(NozzleVolumeType::Standard),
        "1" | "High Flow" => Some(NozzleVolumeType::HighFlow),
        "2" | "Hybrid" => Some(NozzleVolumeType::Hybrid),
        "3" | "TPU High Flow" => Some(NozzleVolumeType::TpuHighFlow),
        "5" | "E3D High Flow" => Some(NozzleVolumeType::E3dHighFlow),
        "6" | "Extra High Flow" => Some(NozzleVolumeType::ExtraHighFlow),
        _ => None,
    }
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
    let colours = strings(config, "filament_colour");
    let diameters = strings(config, "filament_diameter");
    let filament_count = if !colours.is_empty() {
        colours.len()
    } else {
        diameters.len()
    };
    let volumes = integers(config, "filament_volume_map");
    let mut filament_nozzle = NozzleVolumeType::Standard;
    if filament_count > 0 && volumes.len() == filament_count && slot < filament_count {
        let Some(volume) = parse_nozzle_volume(&volumes[slot].to_string()) else {
            return out;
        };
        filament_nozzle = volume;
    }
    if filament_nozzle == NozzleVolumeType::Hybrid {
        filament_nozzle = NozzleVolumeType::Standard;
    }
    let Some(printer_nozzle) = parse_nozzle_volume(&nozzle_volumes[extruder as usize - 1]) else {
        return out;
    };
    let nozzle = if printer_nozzle == NozzleVolumeType::Hybrid {
        filament_nozzle
    } else {
        printer_nozzle
    };
    let Some(extruder_type) = parse_extruder_type(&extruder_types[extruder as usize - 1]) else {
        return out;
    };
    let required = canonical_variant(extruder_type, nozzle);
    out.required_variant = required.clone();
    if let Some(exact) = match_variant_raw(config, Some(slot), &required) {
        out.file_column = Some(exact);
        out.exact = true;
        out.used_variant = required;
    }
    out
}

fn normalized_keys(
    entry: &PublishedMaterialEntry,
    resolved: &PublishResolvedColumn,
    columns: &[usize],
) -> Vec<String> {
    let mut keys = Vec::with_capacity(entry.keys.len());
    let mut seen = std::collections::BTreeSet::new();
    for key in &entry.keys {
        let base = publish_base_key(key);
        let mut normalized = key.clone();
        if crate::filament_options_with_variant().contains(&base) {
            let supplied = publish_key_index(key);
            if supplied.is_some_and(|column| !columns.contains(&column)) {
                continue;
            }
            if supplied.is_none()
                && let Some(column) = resolved.file_column
            {
                normalized = format!("{base}#{column}");
            }
        }
        if seen.insert(normalized.clone()) {
            keys.push(normalized);
        }
    }
    keys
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
        let has_variant_key = entry.keys.iter().any(|key| {
            let base = publish_base_key(key);
            crate::filament_options_with_variant().contains(&base)
        });
        if !resolved.exact
            && has_variant_key
            && let Some(column) = resolved.file_column
            && columns.contains(&column)
        {
            notices.push(format!(
                "Slot {}: the printer needs the \"{}\" variant, which the filament does not define. Publishing the values printed with \"{}\".",
                entry.slot + 1,
                resolved.required_variant,
                resolved.used_variant
            ));
        }
        entry.keys = normalized_keys(entry, &resolved, &columns);
    }
}
