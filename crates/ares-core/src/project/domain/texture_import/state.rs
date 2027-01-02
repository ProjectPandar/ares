//! Dialog entry state: normalisation, virtual-filament compaction and display
//! numbers (`TextureImportDialog.cpp:2801-3023`).

use std::collections::{BTreeMap, BTreeSet};

use super::{
    DialogFilament, FilamentKind, TexturedMatchState, color::calc_rgb_color_difference_by_ciede2000,
};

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
    (components, ratios): (Vec<usize>, Vec<i32>),
) -> usize {
    let index = state.filaments.len();
    let hex = normalize_hex(&hex);
    let name = match kind {
        FilamentKind::ExistingPhysical | FilamentKind::ExistingMixed => {
            if preset.is_empty() {
                format!("Filament {}", index + 1)
            } else {
                preset_label(&preset)
            }
        }
        FilamentKind::NewPhysical | FilamentKind::NewMixed => "Bambu PLA Basic".to_owned(),
    };
    state.filaments.push(DialogFilament {
        color: rgba_from_hex(&hex),
        hex,
        kind,
        name,
        preset,
        components,
        ratios,
        number: 0,
    });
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
        let color = state.filaments[index].color;
        matching.filament_color = color;
        matching.delta_e = if index >= state.existing_count {
            0.0
        } else {
            compute_delta_e(matching.cluster_color, color)
        };
    }
}

pub(super) fn assign_display_numbers(state: &mut TexturedMatchState) {
    let mut next = 1usize;
    for kind in [
        FilamentKind::ExistingPhysical,
        FilamentKind::NewPhysical,
        FilamentKind::ExistingMixed,
        FilamentKind::NewMixed,
    ] {
        for filament in &mut state.filaments {
            if filament.kind == kind {
                filament.number = next;
                next += 1;
            }
        }
    }
}

pub fn compact_used_virtual_filaments(state: &mut TexturedMatchState) {
    compact_used_virtuals(state);
    recompute_match_colors(state);
    assign_display_numbers(state);
}

fn new_mixed_dependencies(
    state: &TexturedMatchState,
    used: &BTreeSet<usize>,
    existing_count: usize,
) -> Vec<usize> {
    let mut dependencies = Vec::new();
    for &index in used {
        let filament = &state.filaments[index];
        if filament.kind != FilamentKind::NewMixed {
            continue;
        }
        for &component in &filament.components {
            if component >= existing_count {
                dependencies.push(component);
            }
        }
    }
    dependencies
}

fn compact_used_virtuals(state: &mut TexturedMatchState) {
    if state.matches.is_empty() {
        return;
    }
    let existing_count = state.existing_count;
    let mut used: BTreeSet<usize> = BTreeSet::new();
    for matching in &state.matches {
        if let Some(index) = matching.filament_index
            && index >= existing_count
        {
            used.insert(index);
        }
    }
    used.extend(new_mixed_dependencies(state, &used, existing_count));

    let mut order: Vec<usize> = (0..existing_count).collect();
    let mut new_index = BTreeMap::new();
    for &old_index in &used {
        new_index.insert(old_index, order.len());
        order.push(old_index);
    }
    let mut filaments: Vec<DialogFilament> = order
        .iter()
        .map(|&old| state.filaments[old].clone())
        .collect();
    for filament in filaments.iter_mut().skip(existing_count) {
        if filament.kind != FilamentKind::NewMixed {
            continue;
        }
        for component in &mut filament.components {
            if *component >= existing_count {
                *component = new_index[component];
            }
        }
    }
    for matching in &mut state.matches {
        if let Some(index) = matching.filament_index
            && index >= existing_count
        {
            matching.filament_index = Some(new_index[&index]);
        }
    }
    state.filaments = filaments;
}
