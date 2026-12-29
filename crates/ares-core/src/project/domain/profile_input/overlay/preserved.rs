//! Preserve a project's edited-preset keys when an explicit plater selection keeps
//! the same preset for that kind (`PresetBundle`'s edited copies): a selected
//! preset that differs replaces the edits of that kind.

use crate::SliceError;
use crate::options::{
    ProjectSettings, registry::filament_options_with_variant, unescape_strings_cstyle,
};
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

pub(crate) fn preserve_embedded_edits(
    embedded: &ProjectSettingsRaw,
    merged: &mut ProjectSettingsRaw,
    settings: &ProjectSettings,
) -> Result<bool, SliceError> {
    let Some(columns_value) = embedded.get("different_settings_to_system") else {
        return Ok(false);
    };
    let embedded_names = list_strings(embedded.get("filament_settings_id"));
    let embedded_count = embedded_names.len();
    let columns = decode_columns(columns_value, embedded_count)?;
    if columns.iter().all(Vec::is_empty) {
        return Ok(false);
    }
    let selected_names = &settings.project.preset.filament_settings_id.0;
    let selected_count = selected_names.len();
    let mut preserved = vec![Vec::<String>::new(); selected_count + 2];

    if scalar(embedded, "printer_settings_id").as_deref()
        == Some(settings.project.preset.printer_settings_id.0.as_str())
    {
        for key in columns.get(embedded_count + 1).into_iter().flatten() {
            if let Some(value) = embedded.get(key) {
                merged.insert(key.clone(), value.clone());
                preserved[selected_count + 1].push(key.clone());
            }
        }
    }
    if scalar(embedded, "print_settings_id").as_deref()
        == Some(settings.project.preset.print_settings_id.0.as_str())
    {
        for key in columns.first().into_iter().flatten() {
            if let Some(value) = embedded.get(key) {
                merged.insert(key.clone(), value.clone());
                preserved[0].push(key.clone());
            }
        }
    }
    let embedded_layout = slot_layout(embedded, embedded_count);
    let selected_layout = slot_layout(merged, selected_count);
    for slot in 0..selected_count.min(embedded_count) {
        if selected_names.get(slot) != embedded_names.get(slot) {
            continue;
        }
        let Some(keys) = columns.get(1 + slot) else {
            continue;
        };
        for key in keys {
            let Some(value) = embedded.get(key) else {
                continue;
            };
            if filament_options_with_variant().contains(&key.as_str()) {
                restore_variant_slot(
                    merged,
                    key,
                    value,
                    slot,
                    (&embedded_layout, &selected_layout),
                )?;
            } else {
                restore_slot_value(merged, key, value, slot)?;
            }
            preserved[1 + slot].push(key.clone());
        }
    }
    if let Some(colours) = embedded.get("filament_multi_colour") {
        merged.insert("filament_multi_colour".to_owned(), colours.clone());
    }
    let any = preserved.iter().any(|keys| !keys.is_empty());
    merge_dirty_columns(merged, &preserved, selected_count)?;
    Ok(any)
}

fn scalar(raw: &ProjectSettingsRaw, key: &str) -> Option<String> {
    raw.get(key).and_then(RawConfigValue::token)
}

fn list_strings(value: Option<&RawConfigValue>) -> Vec<String> {
    value
        .into_iter()
        .flat_map(|value| (0..value.len()).filter_map(move |index| value.element(index)))
        .filter_map(RawConfigValue::token)
        .collect()
}

fn decode_columns(
    value: &RawConfigValue,
    filament_count: usize,
) -> Result<Vec<Vec<String>>, SliceError> {
    let len = (filament_count + 2).max(value.len());
    let mut columns = Vec::with_capacity(len);
    for index in 0..len {
        let token = value
            .element(index)
            .and_then(RawConfigValue::token)
            .unwrap_or_default();
        columns.push(unescape_strings_cstyle(&token).map_err(SliceError::InvalidInput)?);
    }
    Ok(columns)
}

fn merge_dirty_columns(
    merged: &mut ProjectSettingsRaw,
    preserved: &[Vec<String>],
    filament_count: usize,
) -> Result<(), SliceError> {
    if preserved.iter().all(Vec::is_empty) {
        return Ok(());
    }
    let existing = merged
        .get("different_settings_to_system")
        .map(|value| decode_columns(value, filament_count))
        .transpose()?
        .unwrap_or_else(|| vec![Vec::new(); filament_count + 2]);
    let mut columns = existing;
    columns.resize(filament_count + 2, Vec::new());
    for (index, keys) in preserved.iter().enumerate() {
        let Some(column) = columns.get_mut(index) else {
            continue;
        };
        for key in keys {
            if !column.iter().any(|existing| existing == key) {
                column.push(key.clone());
            }
        }
        column.sort();
    }
    let encoded = columns
        .iter()
        .map(|keys| {
            keys.iter()
                .map(|key| crate::options::escape_string_vector_element(key, keys.len()))
                .collect::<Vec<_>>()
                .join(";")
        })
        .map(RawConfigValue::Text)
        .collect();
    merged.insert(
        "different_settings_to_system".to_owned(),
        RawConfigValue::List(encoded),
    );
    Ok(())
}

struct SlotLayout {
    ranges: Vec<(usize, usize)>,
    variants: Vec<String>,
}

fn slot_layout(raw: &ProjectSettingsRaw, count: usize) -> SlotLayout {
    let variants = list_strings(raw.get("filament_extruder_variant"));
    let mut owners = list_strings(raw.get("filament_self_index"))
        .into_iter()
        .filter_map(|value| value.parse::<i32>().ok())
        .collect::<Vec<_>>();
    let max = owners.iter().copied().max().unwrap_or(0);
    let min = owners.iter().copied().min().unwrap_or(1);
    if owners.len() < count || max != count as i32 || min < 1 {
        owners = (1..=count as i32).collect();
    }
    let mut starts = vec![0usize; count];
    let mut counts = vec![1usize; count];
    let mut group = 0usize;
    let mut current = 0i32;
    for (index, &owner) in owners.iter().enumerate() {
        if owner > current {
            current = owner;
            if group < count {
                starts[group] = index;
                counts[group] = 1;
            }
            group += 1;
        } else if group > 0 {
            counts[group - 1] += 1;
        }
    }
    SlotLayout {
        ranges: starts.into_iter().zip(counts).collect(),
        variants,
    }
}

fn restore_variant_slot(
    merged: &mut ProjectSettingsRaw,
    key: &str,
    embedded: &RawConfigValue,
    slot: usize,
    layouts: (&SlotLayout, &SlotLayout),
) -> Result<(), SliceError> {
    let (embedded_layout, selected_layout) = layouts;
    let (Some(&(old_start, old_count)), Some(&(new_start, new_count))) = (
        embedded_layout.ranges.get(slot),
        selected_layout.ranges.get(slot),
    ) else {
        return Ok(());
    };
    let old_values = list_values(embedded);
    let Some(RawConfigValue::List(values)) = merged.get_mut(key) else {
        return Ok(());
    };
    let old_first = old_values.first().cloned();
    for offset in 0..new_count {
        let variant = selected_layout
            .variants
            .get(new_start + offset)
            .map(String::as_str)
            .unwrap_or_default();
        let source = embedded_layout
            .variants
            .get(old_start..old_start + old_count)
            .and_then(|variants| variants.iter().position(|name| name == variant))
            .and_then(|relative| old_values.get(old_start + relative).cloned())
            .or_else(|| old_first.clone());
        if let Some(value) = source {
            if values.len() <= new_start + offset {
                let pad = values.first().cloned().unwrap_or_else(|| value.clone());
                values.resize(new_start + offset + 1, pad);
            }
            values[new_start + offset] = value;
        }
    }
    Ok(())
}

fn restore_slot_value(
    merged: &mut ProjectSettingsRaw,
    key: &str,
    embedded: &RawConfigValue,
    slot: usize,
) -> Result<(), SliceError> {
    let value = embedded
        .element(slot)
        .or_else(|| embedded.element(0))
        .cloned();
    let Some(value) = value else {
        return Ok(());
    };
    let Some(RawConfigValue::List(values)) = merged.get_mut(key) else {
        return Ok(());
    };
    if values.len() <= slot {
        let pad = values.first().cloned().unwrap_or_else(|| value.clone());
        values.resize(slot + 1, pad);
    }
    values[slot] = value;
    Ok(())
}

fn list_values(value: &RawConfigValue) -> Vec<RawConfigValue> {
    (0..value.len())
        .filter_map(|index| value.element(index).cloned())
        .collect()
}
