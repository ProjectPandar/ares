//! Auto-mix, reset and "+ Add Material" for the Import Model dialog
//! (`TextureImportDialog.cpp:3044-3357,2801-2976`).

use std::collections::BTreeMap;

use super::{
    AutoMixMode, ExistingFilament, TexturedMatchState,
    apply::do_auto_match,
    decompose::{add_virtual_mixed, add_virtual_physical, recipe::is_pla_basic},
    state::{
        assign_display_numbers, compact_used_virtual_filaments, compute_delta_e, is_mixed,
        normalize_hex,
    },
};
use crate::{ColorDecomposeMode, color_decompose_hex_to_rgb, lookup_standard_recipe};

fn find_or_add_base_physical(
    state: &mut TexturedMatchState,
    color_hex: &str,
    dropped: &mut bool,
) -> Option<usize> {
    let normalized = normalize_hex(color_hex);
    for index in 0..state.filaments.len() {
        let filament = &state.filaments[index];
        if !super::state::is_physical(filament.kind) {
            continue;
        }
        if normalize_hex(&filament.hex) != normalized {
            continue;
        }
        if is_pla_basic(state, index) {
            return Some(index);
        }
    }
    add_virtual_physical(state, &normalized, dropped)
}

fn find_existing_mixed(
    state: &TexturedMatchState,
    components: &[usize],
    ratios: &[i32],
) -> Option<usize> {
    (0..state.filaments.len()).find(|&index| {
        let filament = &state.filaments[index];
        is_mixed(filament.kind)
            && filament.components.as_slice() == components
            && filament.ratios.as_slice() == ratios
    })
}

/// `apply_auto_standard_mix` (`TextureImportDialog.cpp:3105-3202`).
pub fn auto_mix(state: &mut TexturedMatchState, mode: AutoMixMode) -> bool {
    state.auto_mix_mode = mode;
    if state.matches.is_empty() {
        return false;
    }
    let mut dropped = false;
    let recipe_mode = match mode {
        AutoMixMode::Cmyw => ColorDecomposeMode::Cmyw,
        AutoMixMode::Rybw => ColorDecomposeMode::Rybw,
    };
    let mut changed = false;
    let match_count = state.matches.len();
    for row in 0..match_count {
        let cluster_color = state.matches[row].cluster_color;
        let Some(target) = color_decompose_hex_to_rgb(&super::state::hex_of_rgb(cluster_color))
        else {
            continue;
        };
        let recipe = lookup_standard_recipe(target, recipe_mode, "PLA Basic");
        if !recipe.valid || recipe.components.len() < 2 {
            continue;
        }
        let mut component_indices = Vec::with_capacity(recipe.components.len());
        let mut ratios = Vec::with_capacity(recipe.components.len());
        let mut missing = false;
        for component in &recipe.components {
            match find_or_add_base_physical(state, &component.color_hex, &mut dropped) {
                Some(index) => {
                    component_indices.push(index);
                    ratios.push(component.ratio);
                }
                None => {
                    missing = true;
                    break;
                }
            }
        }
        if missing || component_indices.len() < 2 || component_indices.len() != ratios.len() {
            continue;
        }
        let mixed = find_existing_mixed(state, &component_indices, &ratios).or_else(|| {
            add_virtual_mixed(
                state,
                &recipe.matched_color_hex,
                &component_indices,
                &ratios,
                &mut dropped,
            )
        });
        let Some(mixed_index) = mixed else {
            continue;
        };
        let color = state.filaments[mixed_index].color;
        let delta = if mixed_index >= state.existing_count {
            0.0
        } else {
            compute_delta_e(cluster_color, color)
        };
        let matching = &mut state.matches[row];
        matching.filament_index = Some(mixed_index);
        matching.filament_color = color;
        matching.delta_e = delta;
        changed = true;
    }
    state.dropped = dropped;
    if !changed {
        return false;
    }
    state.auto_mix_applied = true;
    compact_used_virtual_filaments(state);
    true
}

/// `reset_auto_mix` (`TextureImportDialog.cpp:3204-3232`): clear mixed
/// targets, run baseline auto-match and keep the previous row order.
pub fn reset_auto_mix(
    state: &TexturedMatchState,
    cluster_colors: &[[u8; 3]],
    existing: &[ExistingFilament],
    auto_merge: bool,
) -> TexturedMatchState {
    if !state.auto_mix_applied {
        return state.clone();
    }
    let mut cleared = state.clone();
    for matching in &mut cleared.matches {
        let Some(index) = matching.filament_index else {
            continue;
        };
        if index < cleared.filaments.len() && is_mixed(cleared.filaments[index].kind) {
            matching.filament_index = None;
        }
    }
    let previous = cleared.matches;
    let mut next = do_auto_match(cluster_colors, existing, auto_merge);
    let mut order: BTreeMap<usize, usize> = BTreeMap::new();
    for (position, matching) in previous.iter().enumerate() {
        order.entry(matching.cluster_index).or_insert(position);
    }
    next.matches
        .sort_by_key(|matching| order.get(&matching.cluster_index).copied());
    next.auto_mix_mode = state.auto_mix_mode;
    compact_used_virtual_filaments(&mut next);
    next
}

/// `on_add_filament` (`TextureImportDialog.cpp:3403-3419`).
pub fn add_material(state: &mut TexturedMatchState, cluster_index: usize, hex: &str) -> bool {
    let mut dropped = state.dropped;
    let Some(index) = add_virtual_physical(state, hex, &mut dropped) else {
        state.dropped = dropped;
        return false;
    };
    state.dropped = dropped;
    let Some(matching) = state
        .matches
        .iter_mut()
        .find(|matching| matching.cluster_index == cluster_index)
    else {
        return false;
    };
    let color = state.filaments[index].color;
    matching.filament_index = Some(index);
    matching.filament_color = color;
    matching.delta_e = if index >= state.existing_count {
        0.0
    } else {
        compute_delta_e(matching.cluster_color, color)
    };
    assign_display_numbers(state);
    true
}
