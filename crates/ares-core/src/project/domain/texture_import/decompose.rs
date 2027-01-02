//! The dialog's Decompose Color flow (`ColorDecomposeDialog.cpp`,
//! `ColorDecomposeSupport.hpp`, `TextureImportDialog.cpp:3244-3357`).

pub(super) mod recipe;

use serde::Serialize;

use self::recipe::{
    MAX_FILAMENTS, compute_modes, is_official_basic, material_result, physical_indices,
    standard_result,
};
use super::{
    FilamentKind, TexturedMatchState,
    state::{
        add_entry, compute_delta_e, compute_display_numbers, hex_of_rgb, is_physical,
        normalize_hex, preset_type,
    },
};
use crate::ColorDecomposeMode;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecomposeComponentState {
    pub color_hex: String,
    pub ratio: i32,
    pub filament_index: i32,
    pub base_color: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecomposeModeState {
    pub mode: ColorDecomposeMode,
    pub matched_color_hex: String,
    pub matched_rgb: [u8; 3],
    pub components: Vec<DecomposeComponentState>,
    pub visible: bool,
    pub warning: Option<String>,
    pub ok: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecomposeTypeOption {
    pub label: String,
    pub filament_type: String,
    pub group: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecomposeDialogState {
    pub target_color_hex: String,
    pub target_rgb: [u8; 3],
    pub preferred_type: String,
    pub options: Vec<DecomposeTypeOption>,
    pub modes: Vec<DecomposeModeState>,
    pub initial_mode: ColorDecomposeMode,
    pub no_cards_hint: bool,
}

fn default_options(state: &TexturedMatchState) -> Vec<DecomposeTypeOption> {
    let mut options = Vec::new();
    let mut seen = Vec::new();
    for index in physical_indices(state) {
        let filament_type = preset_type(state.presets.get(index).map_or("", String::as_str));
        if seen.contains(&filament_type) {
            continue;
        }
        seen.push(filament_type.clone());
        options.push(DecomposeTypeOption {
            label: state
                .names
                .get(index)
                .cloned()
                .unwrap_or_else(|| format!("Filament {}", index + 1)),
            filament_type,
            group: "project".to_owned(),
        });
    }
    options.push(DecomposeTypeOption {
        label: "Bambu PLA Basic".to_owned(),
        filament_type: "PLA Basic".to_owned(),
        group: "standard".to_owned(),
    });
    options
}

fn default_preferred(options: &[DecomposeTypeOption]) -> String {
    options
        .iter()
        .find(|option| option.group == "project")
        .or_else(|| options.first())
        .map_or_else(
            || "PLA Basic".to_owned(),
            |option| option.filament_type.clone(),
        )
}

pub fn decompose_dialog_state(
    state: &TexturedMatchState,
    cluster_index: usize,
    preferred_type: Option<&str>,
) -> DecomposeDialogState {
    let options = default_options(state);
    let preferred_type = preferred_type
        .filter(|value| options.iter().any(|option| option.filament_type == *value))
        .map_or_else(|| default_preferred(&options), str::to_owned);
    let color = state
        .matches
        .iter()
        .find(|matching| matching.cluster_index == cluster_index)
        .map_or([0, 0, 0], |matching| matching.cluster_color);
    let target_hex = hex_of_rgb(color);
    let modes = compute_modes(state, color, &target_hex, &preferred_type);
    let initial_mode = if modes[0].visible {
        ColorDecomposeMode::MaterialList
    } else if modes[1].visible {
        ColorDecomposeMode::Cmyw
    } else if modes[2].visible {
        ColorDecomposeMode::Rybw
    } else {
        ColorDecomposeMode::MaterialList
    };
    let no_cards_hint = !modes.iter().any(|mode| mode.visible);
    DecomposeDialogState {
        target_color_hex: target_hex,
        target_rgb: color,
        preferred_type,
        options,
        modes,
        initial_mode,
        no_cards_hint,
    }
}

pub(super) fn add_virtual_physical(
    state: &mut TexturedMatchState,
    color_hex: &str,
    dropped: &mut bool,
) -> Option<usize> {
    if state.colors.len() >= MAX_FILAMENTS {
        *dropped = true;
        return None;
    }
    Some(add_entry(
        state,
        FilamentKind::NewPhysical,
        normalize_hex(color_hex),
        String::new(),
        Vec::new(),
        Vec::new(),
    ))
}

pub(super) fn add_virtual_mixed(
    state: &mut TexturedMatchState,
    color_hex: &str,
    components: &[usize],
    ratios: &[i32],
    dropped: &mut bool,
) -> Option<usize> {
    if components.len() < 2
        || components.len() != ratios.len()
        || components
            .iter()
            .any(|&index| index >= state.colors.len() || !is_physical(state.kinds[index]))
    {
        return None;
    }
    if state.colors.len() >= MAX_FILAMENTS {
        *dropped = true;
        return None;
    }
    Some(add_entry(
        state,
        FilamentKind::NewMixed,
        normalize_hex(color_hex),
        String::new(),
        components.to_vec(),
        ratios.to_vec(),
    ))
}

/// `add_decomposed_mixed_filament` (`TextureImportDialog.cpp:3244-3357`):
/// takes the selected mode result and maps the row to the new mixed slot.
pub fn apply_decomposed_mixed(
    state: &mut TexturedMatchState,
    cluster_index: usize,
    mode: ColorDecomposeMode,
    preferred_type: &str,
) -> bool {
    let Some(color) = state
        .matches
        .iter()
        .find(|matching| matching.cluster_index == cluster_index)
        .map(|matching| matching.cluster_color)
    else {
        return false;
    };
    let target_hex = hex_of_rgb(color);
    let result = match mode {
        ColorDecomposeMode::MaterialList => {
            material_result(state, color, &target_hex, preferred_type)
        }
        _ => standard_result(mode, color, &target_hex, preferred_type),
    };
    if result.components.len() < 2 {
        return false;
    }
    let physical = physical_indices(state);
    let mut component_indices = Vec::with_capacity(result.components.len());
    let mut ratios = Vec::with_capacity(result.components.len());
    let mut dropped = state.dropped;
    for component in &result.components {
        ratios.push(component.ratio);
        if component.filament_index > 0 {
            let physical_idx = (component.filament_index - 1) as usize;
            let Some(&dialog_index) = physical.get(physical_idx) else {
                return false;
            };
            component_indices.push(dialog_index);
            continue;
        }
        let comp_hex = normalize_hex(&component.color_hex);
        let existing = (0..state.kinds.len()).find(|&index| {
            is_physical(state.kinds[index])
                && normalize_hex(state.hexes.get(index).map_or("", String::as_str)) == comp_hex
                && is_official_basic(state, index)
        });
        let index = match existing {
            Some(index) => index,
            None => match add_virtual_physical(state, &comp_hex, &mut dropped) {
                Some(index) => index,
                None => {
                    state.dropped = dropped;
                    return false;
                }
            },
        };
        component_indices.push(index);
    }
    let mixed_hex = normalize_hex(&result.matched_hex);
    let Some(mixed_index) =
        add_virtual_mixed(state, &mixed_hex, &component_indices, &ratios, &mut dropped)
    else {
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
    matching.filament_index = Some(mixed_index);
    matching.filament_color = state.colors[mixed_index];
    matching.delta_e = if mixed_index >= state.existing_count {
        0.0
    } else {
        compute_delta_e(matching.cluster_color, matching.filament_color)
    };
    state.display_numbers = compute_display_numbers(state);
    true
}
