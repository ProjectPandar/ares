//! Recipe lookup and mode cards for the Decompose Color dialog
//! (`ColorDecomposeDialog.cpp:864-960`).

use super::super::{
    FilamentKind, TexturedMatchState,
    state::{hex_of_rgb, is_physical, normalize_hex, preset_type, rgb_from_hex},
};
use super::{DecomposeComponentState, DecomposeModeState};
use crate::{
    ColorDecomposeMode, ColorDecomposePhysicalFilament, ColorDecomposeRgb, lookup_standard_recipe,
    recommend_from_physical_filaments,
};

pub(crate) const MAX_FILAMENTS: usize = 32;

#[derive(Clone, Debug)]
pub(super) struct InternalComponent {
    pub color_hex: String,
    pub ratio: i32,
    pub filament_index: i32,
    pub base_color: String,
}

#[derive(Clone, Debug)]
pub(super) struct InternalResult {
    pub matched_hex: String,
    pub components: Vec<InternalComponent>,
}

pub(super) fn material_matches(a: &str, b: &str) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    a == b || a == format!("{b} Basic") || b == format!("{a} Basic")
}

pub(super) fn is_official_basic(state: &TexturedMatchState, index: usize) -> bool {
    if !is_physical(state.kinds[index]) {
        return false;
    }
    let preset = state.presets.get(index).map_or("", String::as_str);
    let name = state.names.get(index).map_or("", String::as_str);
    preset.contains("Bambu PLA Basic")
        || preset.contains("Bambu PETG Basic")
        || (state.kinds[index] == FilamentKind::NewPhysical && name.contains("Bambu PLA Basic"))
}

pub(crate) fn is_pla_basic(state: &TexturedMatchState, index: usize) -> bool {
    let preset = state.presets.get(index).map_or("", String::as_str);
    let name = state.names.get(index).map_or("", String::as_str);
    let material = preset_type(preset);
    material == "PLA Basic"
        || material == "PLA"
        || name.contains("PLA Basic")
        || preset_type(name) == "PLA Basic"
}

pub(super) fn physical_indices(state: &TexturedMatchState) -> Vec<usize> {
    (0..state.existing_count)
        .filter(|&index| state.kinds.get(index) == Some(&FilamentKind::ExistingPhysical))
        .collect()
}

pub(super) fn type_of(state: &TexturedMatchState, index: usize) -> String {
    preset_type(state.presets.get(index).map_or("", String::as_str))
}

fn base_hex(mode: ColorDecomposeMode, base: &str) -> &'static str {
    match (mode, base) {
        (ColorDecomposeMode::Cmyw, "Cyan") => "#0086D6",
        (ColorDecomposeMode::Cmyw, "Magenta") => "#EC008C",
        (ColorDecomposeMode::Cmyw, "Yellow") => "#F4EE2A",
        (ColorDecomposeMode::Cmyw, "White") => "#FFFFFF",
        (ColorDecomposeMode::Rybw, "Red") => "#C12E1F",
        (ColorDecomposeMode::Rybw, "Yellow") => "#F4EE2A",
        (ColorDecomposeMode::Rybw, "Blue") => "#0A2989",
        (ColorDecomposeMode::Rybw, "White") => "#FFFFFF",
        _ => "#000000",
    }
}

fn single_base_result(
    mode: ColorDecomposeMode,
    target_hex: &str,
    preferred_type: &str,
) -> Option<InternalResult> {
    if preferred_type != "PLA Basic" {
        return None;
    }
    let bases: &[&str] = if mode == ColorDecomposeMode::Cmyw {
        &["Cyan", "Magenta", "Yellow", "White"]
    } else {
        &["Red", "Yellow", "Blue", "White"]
    };
    for &base in bases {
        let hex = base_hex(mode, base);
        if normalize_hex(hex) == target_hex {
            return Some(InternalResult {
                matched_hex: hex.to_owned(),
                components: vec![InternalComponent {
                    color_hex: hex.to_owned(),
                    ratio: 100,
                    filament_index: -1,
                    base_color: base.to_owned(),
                }],
            });
        }
    }
    None
}

fn fallback_result(components: Vec<InternalComponent>, target_hex: &str) -> InternalResult {
    let total: i32 = components.iter().map(|component| component.ratio).sum();
    let total = if total <= 0 { 100 } else { total };
    let mut sum = [0.0_f64; 3];
    for component in &components {
        let rgb = rgb_from_hex(&component.color_hex);
        let weight = f64::from(component.ratio) / f64::from(total);
        for channel in 0..3 {
            sum[channel] += f64::from(rgb[channel]) * weight;
        }
    }
    let matched = if components.is_empty() {
        target_hex.to_owned()
    } else {
        hex_of_rgb(sum.map(|value| value.clamp(0.0, 255.0) as u8))
    };
    InternalResult {
        matched_hex: matched,
        components,
    }
}

pub(super) fn standard_result(
    mode: ColorDecomposeMode,
    target: [u8; 3],
    target_hex: &str,
    preferred_type: &str,
) -> InternalResult {
    if let Some(result) = single_base_result(mode, target_hex, preferred_type) {
        return result;
    }
    let target = ColorDecomposeRgb {
        r: target[0],
        g: target[1],
        b: target[2],
    };
    let recipe = lookup_standard_recipe(target, mode, preferred_type);
    if recipe.valid && recipe.components.len() >= 2 {
        return InternalResult {
            matched_hex: recipe.matched_color_hex,
            components: recipe
                .components
                .iter()
                .map(|component| InternalComponent {
                    color_hex: component.color_hex.clone(),
                    ratio: component.ratio,
                    filament_index: 0,
                    base_color: component.base_color.clone(),
                })
                .collect(),
        };
    }
    let (first, second): (&str, &str) = if mode == ColorDecomposeMode::Cmyw {
        ("Yellow", "Cyan")
    } else {
        ("Yellow", "Blue")
    };
    fallback_result(
        vec![
            InternalComponent {
                color_hex: base_hex(mode, first).to_owned(),
                ratio: 50,
                filament_index: -1,
                base_color: first.to_owned(),
            },
            InternalComponent {
                color_hex: base_hex(mode, second).to_owned(),
                ratio: 50,
                filament_index: -1,
                base_color: second.to_owned(),
            },
        ],
        target_hex,
    )
}

pub(super) fn material_result(
    state: &TexturedMatchState,
    target: [u8; 3],
    target_hex: &str,
    preferred_type: &str,
) -> InternalResult {
    let physical = physical_indices(state);
    let filaments: Vec<ColorDecomposePhysicalFilament> = physical
        .iter()
        .enumerate()
        .map(|(position, &index)| ColorDecomposePhysicalFilament {
            color_hex: state.hexes[index].clone(),
            name: state.names[index].clone(),
            material_type: type_of(state, index),
            is_mixed: false,
            filament_index: (position + 1) as u32,
        })
        .collect();
    let target = ColorDecomposeRgb {
        r: target[0],
        g: target[1],
        b: target[2],
    };
    let recipe = recommend_from_physical_filaments(target, &filaments, preferred_type);
    if recipe.valid {
        return InternalResult {
            matched_hex: recipe.matched_color_hex,
            components: recipe
                .components
                .iter()
                .map(|component| InternalComponent {
                    color_hex: component.color_hex.clone(),
                    ratio: component.ratio,
                    filament_index: component.filament_index as i32,
                    base_color: String::new(),
                })
                .collect(),
        };
    }
    let mut components: Vec<InternalComponent> = filaments
        .iter()
        .take(2)
        .map(|filament| InternalComponent {
            color_hex: filament.color_hex.clone(),
            ratio: 50,
            filament_index: filament.filament_index as i32,
            base_color: String::new(),
        })
        .collect();
    if components.is_empty() {
        components.push(InternalComponent {
            color_hex: target_hex.to_owned(),
            ratio: 100,
            filament_index: -1,
            base_color: String::new(),
        });
    } else if components.len() == 1 {
        components[0].ratio = 100;
    }
    fallback_result(components, target_hex)
}

fn mode_warning(
    state: &TexturedMatchState,
    mode: ColorDecomposeMode,
    result: &InternalResult,
) -> Option<String> {
    if result.components.len() < 2 {
        return None;
    }
    let mut missing = 0usize;
    for component in &result.components {
        if component.filament_index > 0 {
            continue;
        }
        let comp_hex = normalize_hex(&component.color_hex);
        let found = (0..state.kinds.len()).any(|index| {
            is_physical(state.kinds[index])
                && normalize_hex(state.hexes.get(index).map_or("", String::as_str)) == comp_hex
                && is_official_basic(state, index)
        });
        if !found {
            missing += 1;
        }
    }
    let needed = state.colors.len() + missing + 1;
    if needed <= MAX_FILAMENTS {
        return None;
    }
    let max = MAX_FILAMENTS;
    Some(match mode {
        ColorDecomposeMode::MaterialList => format!(
            "The material list supports at most {max} colors. After Material List decomposition, the material count would exceed {max}. Please delete unused filaments on the main screen before decomposing."
        ),
        ColorDecomposeMode::Cmyw | ColorDecomposeMode::Rybw => {
            let name = if mode == ColorDecomposeMode::Cmyw {
                "CMYW"
            } else {
                "RYBW"
            };
            format!(
                "The material list supports at most {max} colors. After {name} decomposition, the material count would exceed {max}. Please delete unused filaments on the main screen before decomposing."
            )
        }
    })
}

pub(super) fn compute_modes(
    state: &TexturedMatchState,
    target: [u8; 3],
    target_hex: &str,
    preferred_type: &str,
) -> Vec<DecomposeModeState> {
    let physical = physical_indices(state);
    let same_type_count = physical
        .iter()
        .filter(|&&index| material_matches(&type_of(state, index), preferred_type))
        .count();
    let show_arb = same_type_count >= 2;
    let show_standard = preferred_type == "PLA Basic";
    let mut modes = Vec::with_capacity(3);
    for mode in [
        ColorDecomposeMode::MaterialList,
        ColorDecomposeMode::Cmyw,
        ColorDecomposeMode::Rybw,
    ] {
        let result = match mode {
            ColorDecomposeMode::MaterialList => {
                material_result(state, target, target_hex, preferred_type)
            }
            _ => standard_result(mode, target, target_hex, preferred_type),
        };
        let visible = if mode == ColorDecomposeMode::MaterialList {
            show_arb
        } else {
            show_standard
        };
        let warning = mode_warning(state, mode, &result);
        let matched_match = normalize_hex(&result.matched_hex);
        modes.push(DecomposeModeState {
            mode,
            matched_color_hex: matched_match.clone(),
            matched_rgb: rgb_from_hex(&matched_match),
            components: result
                .components
                .into_iter()
                .map(|component| DecomposeComponentState {
                    color_hex: normalize_hex(&component.color_hex),
                    ratio: component.ratio,
                    filament_index: component.filament_index,
                    base_color: component.base_color,
                })
                .collect(),
            visible,
            ok: visible && warning.is_none(),
            warning,
        });
    }
    modes
}
