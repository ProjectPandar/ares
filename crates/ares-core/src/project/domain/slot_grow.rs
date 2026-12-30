use super::Project;
use super::slot_options::{set_values, text};
use crate::plater::{NewSlot, SlotChange};
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};
use crate::{FilamentSlotState, SliceError};

const SKIPPED_FILAMENT_KEYS: [&str; 17] = [
    "filament_colour",
    "filament_multi_colour",
    "filament_colour_type",
    "filament_ids",
    "filament_settings_id",
    "filament_self_index",
    "filament_extruder_variant",
    "filament_map",
    "filament_nozzle_map",
    "filament_volume_map",
    "filament_is_mixed",
    "filament_mixed_components",
    "filament_mixed_sublayer_ratios",
    "filament_mixed_gradient",
    "filament_mixed_gradient_range",
    "filament_mixed_gradient_curve",
    "filament_mixed_gradient_per_part",
];

/// `GUI_App::load_current_presets` (`GUI_App.cpp:9543-9559`): a multi-tool printer without
/// `single_extruder_multi_material` grows the opened project's filament list to its nozzle
/// count plus mixed slots.
pub(crate) fn grow_opened_project_filaments(
    project: &mut Project,
    original_names: &[String],
) -> Result<bool, SliceError> {
    let raw = &project.documents().project_settings_raw;
    let technology = raw
        .get("printer_technology")
        .and_then(RawConfigValue::token);
    let single_material = raw
        .get("single_extruder_multi_material")
        .and_then(RawConfigValue::token)
        .is_some_and(|value| matches!(value.as_str(), "1" | "true"));
    if technology.as_deref() == Some("SLA") || single_material {
        return Ok(false);
    }
    let nozzles = raw
        .get("nozzle_diameter")
        .map_or(1, RawConfigValue::len)
        .max(1);
    let count = raw.get("filament_colour").map_or(0, RawConfigValue::len);
    let mixed = (0..count)
        .filter(|slot| crate::options::slot_is_mixed(raw, *slot))
        .count();
    let target = nozzles + mixed;
    if target <= count {
        return Ok(false);
    }
    let selected = raw
        .get("filament_settings_id")
        .and_then(|value| value.element(0))
        .and_then(RawConfigValue::token);
    let modified = selected
        .zip(original_names.first())
        .is_some_and(|(selected, original)| selected != *original);
    let columns = if modified { nozzles } else { 1 };
    grow_filament_slots(project, target, columns)?;
    Ok(true)
}

fn numbers(raw: &ProjectSettingsRaw, key: &str) -> Vec<f64> {
    let Some(RawConfigValue::List(values)) = raw.get(key) else {
        return Vec::new();
    };
    values
        .iter()
        .filter_map(RawConfigValue::token)
        .filter_map(|item| item.parse::<f64>().ok())
        .collect()
}

fn expand_filament_options(raw: &mut ProjectSettingsRaw, target: usize, columns: usize) {
    if columns <= 1 {
        return;
    }
    let variants = crate::options::registry::filament_options_with_variant();
    let keys: Vec<_> = raw
        .entries()
        .filter_map(|(key, value)| {
            let RawConfigValue::List(values) = value else {
                return None;
            };
            let expand = values.len() == target
                && crate::profiles::preset_owns_option(crate::ProfileKind::Filament, key)
                && !crate::profiles::is_filament_dev_key(key)
                && !variants.contains(&key.as_str())
                && !SKIPPED_FILAMENT_KEYS.contains(&key.as_str());
            expand.then(|| key.clone())
        })
        .collect();
    for key in keys {
        let Some(RawConfigValue::List(values)) = raw.get(&key) else {
            continue;
        };
        let expanded = values
            .iter()
            .flat_map(|value| std::iter::repeat_n(value.clone(), columns))
            .collect();
        raw.insert(key, RawConfigValue::List(expanded));
    }
}

/// `PresetBundle::set_num_filaments` (`PresetBundle.cpp:4561-4611`): new slots copy the last
/// physical preset and the first colour; `update_multi_material_filament_presets` resizes the
/// flush matrix; each loaded preset lays non-variant filament options out per slot
/// (`Preset::normalize`, `Preset.cpp:531-575`).
fn grow_filament_slots(
    project: &mut Project,
    target: usize,
    preset_columns: usize,
) -> Result<(), SliceError> {
    let old = project.filament_slots().len();
    let raw = &project.documents().project_settings_raw;
    let first_colour = raw
        .get("filament_colour")
        .and_then(|value| value.element(0))
        .cloned()
        .unwrap_or_else(|| text(""));
    let first_type = raw
        .get("filament_colour_type")
        .and_then(|value| value.element(0))
        .cloned()
        .unwrap_or_else(|| text("1"));
    let old_flush = numbers(raw, "flush_multiplier");
    let old_vector = numbers(raw, "flush_volumes_vector");
    let old_matrix = numbers(raw, "flush_volumes_matrix");
    let nozzles = raw
        .get("nozzle_diameter")
        .map_or(1, RawConfigValue::len)
        .max(1);
    for at in old + 1..=target {
        project.apply_slot_options(SlotChange::Insert {
            at: at as i32,
            count: 1,
            slot: NewSlot::Physical(""),
        })?;
    }
    let mut raw = project.documents().project_settings_raw.clone();
    let colours = resize_front(raw.get("filament_colour"), old, target, first_colour);
    set_values(&mut raw, "filament_colour", colours.clone());
    set_values(&mut raw, "filament_multi_colour", colours);
    let types = resize_front(raw.get("filament_colour_type"), old, target, first_type);
    set_values(&mut raw, "filament_colour_type", types);
    let mut flush = FilamentSlotState {
        flush_multiplier: old_flush,
        flush_volumes_vector: old_vector,
        flush_volumes_matrix: old_matrix,
        ..Default::default()
    };
    flush.resize_flush(target, nozzles, |index| (index < old).then_some(index))?;
    for (key, values) in [
        ("flush_multiplier", flush.flush_multiplier),
        ("flush_volumes_vector", flush.flush_volumes_vector),
        ("flush_volumes_matrix", flush.flush_volumes_matrix),
    ] {
        set_values(&mut raw, key, values.into_iter().map(text).collect());
    }
    expand_filament_options(&mut raw, target, preset_columns);
    // Sidebar ExtruderGroup::UpdateAMSCount (Plater.cpp:1526-1535) keeps two empty AMS tables.
    raw.insert_strings(
        "extruder_ams_count",
        &["1#0|4#0".to_owned(), "1#0|4#0".to_owned()],
    );
    project.refresh_slot_settings(&raw)?;
    project.documents.project_settings_raw = raw;
    Ok(())
}

fn resize_front(
    value: Option<&RawConfigValue>,
    old: usize,
    target: usize,
    fill: RawConfigValue,
) -> Vec<RawConfigValue> {
    let mut values = match value {
        Some(RawConfigValue::List(values)) => values.clone(),
        _ => Vec::new(),
    };
    values.truncate(old);
    values.resize(target, fill);
    values
}
