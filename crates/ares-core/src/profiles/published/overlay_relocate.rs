//! `PresetBundle.cpp:6330-6455`: mixed-definition cell relocation.

use crate::PublishedMaterialEntry;
use crate::project::raw_settings::RawConfigValue;

use super::ConfigMap;

pub(super) const MAX_SLOTS: usize = 32;

pub(super) fn material_label(entry: &PublishedMaterialEntry) -> String {
    if !entry.filament_id.is_empty() {
        entry.filament_id.clone()
    } else if !entry.publish_type_value.is_empty() {
        entry.publish_type_value.clone()
    } else {
        entry.filament_type.clone()
    }
}

fn move_cells(
    map: &mut ConfigMap,
    key: &str,
    moves: &[(usize, usize)],
    clear_source: bool,
    default: RawConfigValue,
) {
    if moves.is_empty() {
        return;
    }
    let Some(RawConfigValue::List(items)) = map.get(key) else {
        return;
    };
    let frozen = items.clone();
    let Some(RawConfigValue::List(live)) = map.get_mut(key) else {
        return;
    };
    for &(from, to) in moves {
        let cell = frozen.get(from).cloned().unwrap_or_else(|| default.clone());
        if live.len() <= to {
            live.resize(to + 1, default.clone());
        }
        live[to] = cell;
        if clear_source && from < live.len() {
            live[from] = default.clone();
        }
    }
}

pub(super) fn apply_mixed_config_relocations(
    config: &mut ConfigMap,
    key: &str,
    moves: &[(usize, usize)],
) {
    let default = if matches!(
        key,
        "filament_is_mixed" | "filament_mixed_gradient" | "filament_mixed_gradient_per_part"
    ) {
        RawConfigValue::Text("0".to_owned())
    } else {
        RawConfigValue::Text(String::new())
    };
    move_cells(config, key, moves, false, default);
}

pub(super) fn apply_receiver_mix_relocations(project: &mut ConfigMap, moves: &[(usize, usize)]) {
    if moves.is_empty() {
        return;
    }
    for (key, clear) in [
        ("filament_is_mixed", true),
        ("filament_mixed_gradient", true),
        ("filament_mixed_gradient_per_part", true),
    ] {
        move_cells(
            project,
            key,
            moves,
            clear,
            RawConfigValue::Text("0".to_owned()),
        );
    }
    for (key, clear) in [
        ("filament_mixed_components", true),
        ("filament_mixed_sublayer_ratios", true),
        ("filament_mixed_gradient_range", true),
        ("filament_mixed_gradient_curve", true),
        ("filament_colour", false),
        ("filament_multi_colour", false),
        ("filament_colour_type", false),
    ] {
        move_cells(
            project,
            key,
            moves,
            clear,
            RawConfigValue::Text(String::new()),
        );
    }
    for key in ["filament_map", "filament_nozzle_map", "filament_volume_map"] {
        move_cells(
            project,
            key,
            moves,
            false,
            RawConfigValue::Text("0".to_owned()),
        );
    }
}
