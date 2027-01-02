//! Dialog entry state: normalisation, virtual-filament compaction and display
//! numbers (`TextureImportDialog.cpp:2801-3023`).

use std::collections::{BTreeMap, BTreeSet};

use super::{FilamentKind, TexturedMatchState, color::calc_rgb_color_difference_by_ciede2000};

pub(super) fn normalize_hex(hex: &str) -> String {
    if hex.is_empty() {
        return "#808080".to_owned();
    }
    let with_hash = if hex.starts_with('#') {
        hex.to_owned()
    } else {
        format!("#{hex}")
    };
    with_hash
        .chars()
        .take(7)
        .collect::<String>()
        .to_ascii_uppercase()
}

pub(super) fn rgb_from_hex(hex: &str) -> [u8; 3] {
    let digits = hex.strip_prefix('#').unwrap_or(hex);
    let channel = |start: usize| {
        digits
            .get(start..start + 2)
            .and_then(|part| u8::from_str_radix(part, 16).ok())
            .unwrap_or(0)
    };
    if digits.len() < 6 {
        return [0, 0, 0];
    }
    [channel(0), channel(2), channel(4)]
}

pub(super) fn hex_of_rgb(color: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", color[0], color[1], color[2])
}

pub(super) fn rgba_from_hex(hex: &str) -> [f32; 4] {
    let [r, g, b] = rgb_from_hex(hex);
    [
        f32::from(r) / 255.0_f32,
        f32::from(g) / 255.0_f32,
        f32::from(b) / 255.0_f32,
        1.0,
    ]
}

pub(super) fn preset_label(preset: &str) -> String {
    preset.split(" @").next().unwrap_or(preset).to_owned()
}

pub(super) fn preset_type(preset: &str) -> String {
    if preset.contains("Bambu PLA Basic") {
        "PLA Basic".to_owned()
    } else if preset.contains("Bambu PETG Basic") {
        "PETG Basic".to_owned()
    } else if preset.contains("PETG") {
        "PETG".to_owned()
    } else {
        "PLA".to_owned()
    }
}

pub(super) fn is_physical(kind: FilamentKind) -> bool {
    matches!(
        kind,
        FilamentKind::ExistingPhysical | FilamentKind::NewPhysical
    )
}

pub(super) fn is_mixed(kind: FilamentKind) -> bool {
    matches!(kind, FilamentKind::ExistingMixed | FilamentKind::NewMixed)
}

pub(super) fn add_entry(
    state: &mut TexturedMatchState,
    kind: FilamentKind,
    hex: String,
    preset: String,
    components: Vec<usize>,
    ratios: Vec<i32>,
) -> usize {
    let index = state.colors.len();
    state.colors.push(rgba_from_hex(&hex));
    state.hexes.push(normalize_hex(&hex));
    state.kinds.push(kind);
    state.names.push(match kind {
        FilamentKind::ExistingPhysical | FilamentKind::ExistingMixed => {
            if preset.is_empty() {
                format!("Filament {}", index + 1)
            } else {
                preset_label(&preset)
            }
        }
        FilamentKind::NewPhysical | FilamentKind::NewMixed => "Bambu PLA Basic".to_owned(),
    });
    state.presets.push(preset);
    state.mixed_components.push(components);
    state.mixed_ratios.push(ratios);
    index
}

pub(super) fn compute_delta_e(rgb: [u8; 3], rgba: [f32; 4]) -> f64 {
    let other = [
        (rgba[0] * 255.0_f32) as u8,
        (rgba[1] * 255.0_f32) as u8,
        (rgba[2] * 255.0_f32) as u8,
    ];
    calc_rgb_color_difference_by_ciede2000(rgb, other)
}

pub(super) fn recompute_match_colors(state: &mut TexturedMatchState) {
    for matching in &mut state.matches {
        let Some(index) = matching.filament_index else {
            continue;
        };
        let Some(&color) = state.colors.get(index) else {
            continue;
        };
        matching.filament_color = color;
        matching.delta_e = if index >= state.existing_count {
            0.0
        } else {
            compute_delta_e(matching.cluster_color, color)
        };
    }
}

pub(super) fn compute_display_numbers(state: &TexturedMatchState) -> Vec<usize> {
    let mut result = vec![0usize; state.kinds.len()];
    let mut next = 1usize;
    for kind in [
        FilamentKind::ExistingPhysical,
        FilamentKind::NewPhysical,
        FilamentKind::ExistingMixed,
        FilamentKind::NewMixed,
    ] {
        for (index, &entry_kind) in state.kinds.iter().enumerate() {
            if entry_kind != kind {
                continue;
            }
            if let Some(slot) = result.get_mut(index) {
                *slot = next;
                next += 1;
            }
        }
    }
    result
}

pub fn compact_used_virtual_filaments(state: &mut TexturedMatchState) {
    compact_used_virtuals(state);
    recompute_match_colors(state);
    state.display_numbers = compute_display_numbers(state);
}

fn new_mixed_valid(
    kinds: &[FilamentKind],
    colors_len: usize,
    components: &[usize],
    ratios: &[i32],
) -> bool {
    components.len() >= 2
        && components.len() == ratios.len()
        && components
            .iter()
            .all(|&index| index < kinds.len() && index < colors_len && is_physical(kinds[index]))
}

fn compact_used_virtuals(state: &mut TexturedMatchState) {
    if state.matches.is_empty() {
        return;
    }
    let old_colors = state.colors.clone();
    let old_hexes = state.hexes.clone();
    let old_kinds = state.kinds.clone();
    let old_names = state.names.clone();
    let old_presets = state.presets.clone();
    let old_components = state.mixed_components.clone();
    let old_ratios = state.mixed_ratios.clone();
    let existing_count = state.existing_count.min(old_colors.len());

    let old_valid_mixed = |index: usize| -> bool {
        index < old_kinds.len()
            && old_kinds[index] == FilamentKind::NewMixed
            && new_mixed_valid(
                &old_kinds,
                old_colors.len(),
                old_components.get(index).map(Vec::as_slice).unwrap_or(&[]),
                old_ratios.get(index).map(Vec::as_slice).unwrap_or(&[]),
            )
    };
    let mut used: BTreeSet<usize> = BTreeSet::new();
    for matching in &state.matches {
        if let Some(index) = matching.filament_index
            && index >= existing_count
            && index < old_colors.len()
        {
            if index < old_kinds.len()
                && old_kinds[index] == FilamentKind::NewMixed
                && !old_valid_mixed(index)
            {
                continue;
            }
            used.insert(index);
        }
    }
    let mut added_dependency = true;
    while added_dependency {
        added_dependency = false;
        let snapshot: Vec<usize> = used.iter().copied().collect();
        for index in snapshot {
            if index >= old_kinds.len() || !old_valid_mixed(index) {
                continue;
            }
            for &component in old_components.get(index).map(Vec::as_slice).unwrap_or(&[]) {
                if component >= existing_count
                    && component < old_kinds.len()
                    && used.insert(component)
                {
                    added_dependency = true;
                }
            }
        }
    }

    let mut old_order: Vec<usize> = (0..existing_count).collect();
    let mut old_to_new = BTreeMap::new();
    for &old_index in &used {
        old_to_new.insert(old_index, old_order.len());
        old_order.push(old_index);
    }
    let mut colors = Vec::with_capacity(old_order.len());
    let mut hexes = Vec::with_capacity(old_order.len());
    let mut kinds = Vec::with_capacity(old_order.len());
    let mut names = Vec::with_capacity(old_order.len());
    let mut presets = Vec::with_capacity(old_order.len());
    let mut mixed_components = Vec::with_capacity(old_order.len());
    let mut mixed_ratios = Vec::with_capacity(old_order.len());
    for &old_index in &old_order {
        colors.push(old_colors[old_index]);
        hexes.push(normalize_hex(
            old_hexes.get(old_index).map_or("", String::as_str),
        ));
        kinds.push(old_kinds.get(old_index).copied().unwrap_or_default());
        names.push(
            old_names
                .get(old_index)
                .cloned()
                .unwrap_or_else(|| "Bambu PLA Basic".to_owned()),
        );
        presets.push(old_presets.get(old_index).cloned().unwrap_or_default());
        mixed_components.push(old_components.get(old_index).cloned().unwrap_or_default());
        mixed_ratios.push(old_ratios.get(old_index).cloned().unwrap_or_default());
    }
    let mut invalid_mixed = BTreeSet::new();
    for new_index in existing_count..kinds.len() {
        if kinds[new_index] != FilamentKind::NewMixed {
            continue;
        }
        let old_index = old_order[new_index];
        let old_comp = old_components
            .get(old_index)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let ratios = old_ratios.get(old_index).map(Vec::as_slice).unwrap_or(&[]);
        if old_comp.len() < 2 || old_comp.len() != ratios.len() {
            invalid_mixed.insert(new_index);
            continue;
        }
        let mut mapped = Vec::with_capacity(old_comp.len());
        let mut valid = true;
        for &component in old_comp {
            let new_component = old_to_new.get(&component).copied().unwrap_or(component);
            if new_component >= kinds.len() || !is_physical(kinds[new_component]) {
                valid = false;
                break;
            }
            mapped.push(new_component);
        }
        if valid {
            mixed_components[new_index] = mapped;
            mixed_ratios[new_index] = ratios.to_vec();
        } else {
            invalid_mixed.insert(new_index);
        }
    }
    state.colors = colors;
    state.hexes = hexes;
    state.kinds = kinds;
    state.names = names;
    state.presets = presets;
    state.mixed_components = mixed_components;
    state.mixed_ratios = mixed_ratios;

    let closest = |state: &TexturedMatchState, color: [u8; 3], physical_only: bool| {
        let mut best = None;
        let mut best_delta = f64::MAX;
        for (index, &filament) in state.colors.iter().enumerate().take(32) {
            if physical_only && !is_physical(state.kinds[index]) {
                continue;
            }
            let delta = compute_delta_e(color, filament);
            if delta < best_delta {
                best_delta = delta;
                best = Some(index);
            }
        }
        best
    };
    let old_matches = std::mem::take(&mut state.matches);
    let mut new_matches = Vec::with_capacity(old_matches.len());
    for mut matching in old_matches {
        let Some(old_index) = matching.filament_index else {
            new_matches.push(matching);
            continue;
        };
        if let Some(&new_index) = old_to_new.get(&old_index) {
            matching.filament_index = Some(new_index);
        } else if old_index >= existing_count {
            matching.filament_index = closest(state, matching.cluster_color, false);
        }
        if let Some(index) = matching.filament_index
            && invalid_mixed.contains(&index)
        {
            matching.filament_index = closest(state, matching.cluster_color, true)
                .or_else(|| closest(state, matching.cluster_color, false));
        }
        if let Some(index) = matching.filament_index
            && index < state.colors.len()
        {
            matching.filament_color = state.colors[index];
            matching.delta_e = compute_delta_e(matching.cluster_color, matching.filament_color);
            if index >= state.existing_count {
                matching.delta_e = 0.0;
            }
        }
        new_matches.push(matching);
    }
    state.matches = new_matches;
}
