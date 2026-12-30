//! `Preset.cpp:1907-1914`: a user preset merges over its completed parent by
//! extruder id and variant name, not by flattening the child over the parent.

use crate::{
    ProfileKind, SliceError, SliceOptions,
    options::{json_deserialize, registry},
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

use super::preset_normalization;

pub(in crate::profiles) fn merge_inherited_preset(
    parent: &mut ProjectSettingsRaw,
    child: &ProjectSettingsRaw,
    kind: ProfileKind,
) -> Result<(), SliceError> {
    // Step 2: Preset.cpp:282-290 grows the parent to the child's nozzle count.
    if kind == ProfileKind::Machine {
        let parent_nozzles = parent.get("nozzle_diameter").map(RawConfigValue::len);
        let child_nozzles = child.get("nozzle_diameter").map(RawConfigValue::len);
        if let (Some(parent_nozzles), Some(child_nozzles)) = (parent_nozzles, child_nozzles)
            && child_nozzles > parent_nozzles
        {
            set_num_extruders(parent, child_nozzles)?;
        }
    }

    // Step 3: Preset.cpp:293-350 extends the child alone to its own lengths.
    let mut child = child.clone();
    child
        .normalize_authored_preset_vectors()
        .map_err(SliceError::InvalidInput)?;
    preset_normalization::extend_default_config_length(&mut child)?;

    // Step 4: PrintConfig.cpp:12339-12425 maps the child's variants onto the
    // parent's layout and copies only the differing slots.
    let (id_name, variant_name, key_set1, key_set2): (Option<&str>, &str, &[&str], &[&str]) =
        match kind {
            ProfileKind::Machine => (
                Some("printer_extruder_id"),
                "printer_extruder_variant",
                registry::printer_options_with_variant_1(),
                registry::printer_options_with_variant_2(),
            ),
            ProfileKind::Process => (
                Some("print_extruder_id"),
                "print_extruder_variant",
                registry::print_options_with_variant(),
                &[],
            ),
            ProfileKind::Filament => (
                None,
                "filament_extruder_variant",
                registry::filament_options_with_variant(),
                &[],
            ),
        };
    let cur_ids = id_name.map_or_else(Vec::new, |key| int_list(parent, key));
    let target_ids = id_name.map_or_else(Vec::new, |key| int_list(&child, key));
    let cur_variants = string_list(parent, variant_name);
    let target_variants = string_list(&child, variant_name);
    let cur_count = cur_variants.len();
    let target_count = target_variants.len();
    let mut variant_index = if cur_count > 0 {
        vec![-1; cur_count]
    } else {
        vec![0]
    };
    if target_count == 0 {
        if cur_count > 0 {
            let from_ids: Vec<i64> = if cur_ids.is_empty() {
                Vec::new()
            } else {
                vec![cur_ids[0]]
            };
            variant_index = map_variant_indices(&cur_variants, &cur_ids, &[], &from_ids);
        }
    } else if !cur_ids.is_empty() && cur_count != cur_ids.len() {
        // PrintConfig.cpp:12378-12382: parent layout mismatch leaves the
        // initialized -1 indices, so the parent's values stay.
    } else if !target_ids.is_empty() && target_count != target_ids.len() {
        // PrintConfig.cpp:12384-12388: child layout mismatch likewise.
    } else if cur_count > 0 {
        variant_index = map_variant_indices(&cur_variants, &cur_ids, &target_variants, &target_ids);
    }

    let mut updates = Vec::new();
    for (key, child_value) in child.entries() {
        if Some(key.as_str()) == id_name || key == variant_name {
            continue;
        }
        let Some(parent_value) = parent.get(key) else {
            continue;
        };
        if parent_value == child_value {
            continue;
        }
        let stride = if key_set2.contains(&key.as_str()) {
            2
        } else if key_set1.contains(&key.as_str()) {
            1
        } else {
            0
        };
        if stride == 0 {
            updates.push((key.clone(), child_value.clone()));
            continue;
        }
        let (RawConfigValue::List(parent_items), RawConfigValue::List(child_items)) =
            (parent_value, child_value)
        else {
            updates.push((key.clone(), child_value.clone()));
            continue;
        };
        if parent_items.len() != variant_index.len() * stride {
            // PrintConfig.cpp:12411-12417: legacy/multi-variant length mismatch
            // falls back to the child's explicit value.
            updates.push((key.clone(), child_value.clone()));
            continue;
        }
        let mut mapped = parent_items.clone();
        let keep_nil = super::project_refresh::keys::is_filament_extruder_override_key(key);
        for (slot, &target) in variant_index.iter().enumerate() {
            if target >= 0 {
                copy_variant_slot(
                    &mut mapped,
                    child_items,
                    (slot, target as usize),
                    (stride, keep_nil),
                );
            }
        }
        updates.push((key.clone(), RawConfigValue::List(mapped)));
    }
    for (key, value) in updates {
        parent.insert(key, value);
    }

    // Step 5: Preset.cpp:355-371 pads inherited printer variant vectors and
    // never truncates.
    if kind == ProfileKind::Machine {
        preset_normalization::complete_machine_variants(parent, true)?;
    }
    Ok(())
}

fn copy_variant_slot(
    mapped: &mut [RawConfigValue],
    child: &[RawConfigValue],
    (slot, target): (usize, usize),
    (stride, keep_nil): (usize, bool),
) {
    let source = target * stride;
    if !keep_nil && is_nil(child.get(source)) {
        return;
    }
    for offset in 0..stride {
        let Some(value) = child.get(source + offset) else {
            continue;
        };
        let dest = slot * stride + offset;
        if dest < mapped.len() {
            mapped[dest] = value.clone();
        }
    }
}

fn set_num_extruders(raw: &mut ProjectSettingsRaw, num_extruders: usize) -> Result<(), SliceError> {
    let mut input = ProjectSettingsRaw::default();
    input.extend(
        raw.entries()
            .filter(|(key, _)| {
                matches!(
                    key.as_str(),
                    "extruder_variant_list" | "printer_extruder_id" | "printer_extruder_variant"
                ) || registry::extruder_option_keys().contains(&key.as_str())
                    || registry::printer_options_with_variant_2().contains(&key.as_str())
            })
            .map(|(key, value)| (key.clone(), value.clone())),
    );
    let mut options =
        json_deserialize::deserialize_preset_config::<SliceOptions>(input.into_object())
            .map_err(SliceError::InvalidInput)?;
    options.set_num_extruders(num_extruders)?;
    let mut keys: Vec<&str> = vec![
        "extruder_variant_list",
        "printer_extruder_id",
        "printer_extruder_variant",
    ];
    keys.extend(registry::extruder_option_keys().iter().copied());
    keys.extend(registry::printer_options_with_variant_2().iter().copied());
    keys.sort_unstable();
    keys.dedup();
    for key in keys {
        let created = matches!(
            key,
            "extruder_variant_list" | "printer_extruder_id" | "printer_extruder_variant"
        );
        if (created || raw.contains_key(key))
            && let Some(value) = options.values().get(key)
        {
            raw.insert(
                key.to_owned(),
                serde_json::from_value(value.clone()).unwrap(),
            );
        }
    }
    Ok(())
}

fn int_list(raw: &ProjectSettingsRaw, key: &str) -> Vec<i64> {
    let item = |value: &RawConfigValue| match value {
        RawConfigValue::Number(number) => number.as_i64(),
        RawConfigValue::Text(text) => text.parse::<i64>().ok(),
        _ => None,
    };
    match raw.get(key) {
        Some(RawConfigValue::List(values)) => values.iter().filter_map(item).collect(),
        Some(value) => item(value).into_iter().collect(),
        None => Vec::new(),
    }
}

fn string_list(raw: &ProjectSettingsRaw, key: &str) -> Vec<String> {
    let item = |value: &RawConfigValue| match value {
        RawConfigValue::Text(text) => Some(text.clone()),
        RawConfigValue::Number(number) => Some(number.to_string()),
        _ => None,
    };
    match raw.get(key) {
        Some(RawConfigValue::List(values)) => values.iter().filter_map(item).collect(),
        Some(RawConfigValue::Text(text)) if text.is_empty() => Vec::new(),
        Some(value) => item(value).into_iter().collect(),
        None => Vec::new(),
    }
}

fn is_nil(value: Option<&RawConfigValue>) -> bool {
    match value {
        Some(RawConfigValue::Null) => true,
        Some(RawConfigValue::Text(text)) => text.trim() == "nil",
        _ => false,
    }
}

fn find_variant_index(
    variant: &str,
    variant_id: i64,
    variant_list: &[String],
    variant_ids: &[i64],
) -> i64 {
    let count = if variant_list.is_empty() {
        variant_ids.len()
    } else {
        variant_list.len()
    };
    if count == 0 {
        return 0;
    }
    let same_id = |index: usize| {
        variant_id < 0
            || variant_ids.is_empty()
            || (index < variant_ids.len() && variant_ids[index] == variant_id)
    };
    for (index, name) in variant_list.iter().enumerate() {
        if name == variant && same_id(index) {
            return index as i64;
        }
    }
    for index in 0..count {
        if same_id(index) {
            return index as i64;
        }
    }
    -1
}

fn map_variant_indices(
    variants: &[String],
    ids: &[i64],
    from_variants: &[String],
    from_ids: &[i64],
) -> Vec<i64> {
    let count = if variants.is_empty() {
        ids.len()
    } else {
        variants.len()
    };
    let mut variant_index = vec![0; count];
    for (index, slot) in variant_index.iter_mut().enumerate() {
        if !ids.is_empty() && index >= ids.len() {
            *slot = -1;
            continue;
        }
        let variant = variants.get(index).map(String::as_str).unwrap_or("");
        let variant_id = ids.get(index).copied().unwrap_or(-1);
        *slot = find_variant_index(variant, variant_id, from_variants, from_ids);
    }
    variant_index
}
