//! `ColorDecomposeRecipe.cpp`: recommendations for Decompose Color and the
//! two auto-mix recipe modes.

use serde::{Deserialize, Serialize};

use super::{format_hex, measured, model::lerp, parse_hex};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    #[default]
    MaterialList,
    Cmyw,
    Rybw,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhysicalFilament {
    pub color_hex: String,
    pub name: String,
    #[serde(rename = "type")]
    pub material_type: String,
    pub is_mixed: bool,
    pub filament_index: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Component {
    pub color_hex: String,
    pub base_color: String,
    pub ratio: i32,
    pub filament_index: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Result {
    pub valid: bool,
    pub mode: Mode,
    pub matched_color_hex: String,
    pub components: Vec<Component>,
}

pub fn rgb_to_hex(rgb: Rgb) -> String {
    format_hex([rgb.r, rgb.g, rgb.b])
}

pub fn hex_to_rgb(hex: &str) -> Option<Rgb> {
    if hex.len() < 7 || !hex.starts_with('#') {
        return None;
    }
    let [r, g, b] = parse_hex(hex)?;
    Some(Rgb { r, g, b })
}

fn srgb_to_linear(v: u8) -> f64 {
    let v = f64::from(v) / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn xyz_to_lab_component(v: f64) -> f64 {
    const EPSILON: f64 = 216.0 / 24389.0;
    const KAPPA: f64 = 24389.0 / 27.0;
    if v > EPSILON {
        v.cbrt()
    } else {
        (KAPPA * v + 16.0) / 116.0
    }
}

fn rgb_to_lab(rgb: Rgb) -> [f64; 3] {
    let r = srgb_to_linear(rgb.r);
    let g = srgb_to_linear(rgb.g);
    let b = srgb_to_linear(rgb.b);
    let x = (0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / 0.95047;
    let y = 0.2126729 * r + 0.7151522 * g + 0.0721750 * b;
    let z = (0.0193339 * r + 0.1191920 * g + 0.9503041 * b) / 1.08883;
    let fx = xyz_to_lab_component(x);
    let fy = xyz_to_lab_component(y);
    let fz = xyz_to_lab_component(z);
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}

fn delta_e76(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn material_matches(a: &str, b: &str) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    a == b || a == format!("{b} Basic") || b == format!("{a} Basic")
}

fn ratio_grid(n: usize) -> Vec<Vec<i32>> {
    let mut out = Vec::new();
    if n == 2 {
        for a in (20..=80).step_by(5) {
            out.push(vec![a, 100 - a]);
        }
    } else if n == 3 {
        for a in (20..=60).step_by(5) {
            for b in (20..=80 - a).step_by(5) {
                let c = 100 - a - b;
                if c >= 20 {
                    out.push(vec![a, b, c]);
                }
            }
        }
    }
    out
}

fn blend_multi(hexes: &[String], ratios: &[i32]) -> String {
    if hexes.len() >= 2 && hexes.len() == ratios.len() {
        if let Some(measured) = measured::lookup_measured_blend_color(hexes, ratios) {
            return measured;
        }
    }
    if hexes.is_empty() {
        return "#000000".to_owned();
    }
    if hexes.len() == 1 {
        return format_hex(parse_hex(&hexes[0]).unwrap_or([128; 3]));
    }
    let mut rgb = [128; 3];
    let mut accumulated = 0;
    for (hex, &weight) in hexes.iter().zip(ratios) {
        if weight <= 0 {
            continue;
        }
        let colour = parse_hex(hex).unwrap_or([128; 3]);
        if accumulated == 0 {
            rgb = colour;
            accumulated = weight;
        } else {
            let total = accumulated + weight;
            rgb = lerp(rgb, colour, weight as f32 / total as f32);
            accumulated = total;
        }
    }
    if accumulated == 0 {
        "#000000".to_owned()
    } else {
        format_hex(rgb)
    }
}

fn evaluate_candidate(
    target: Rgb,
    hexes: &[String],
    ratios: &[i32],
    indices: &[u32],
    mode: Mode,
    best_score: &mut f64,
    best: &mut Result,
) {
    let mixed = blend_multi(hexes, ratios);
    let Some(mixed_rgb) = hex_to_rgb(&mixed) else {
        return;
    };
    let score = delta_e76(rgb_to_lab(target), rgb_to_lab(mixed_rgb));
    if score >= *best_score {
        return;
    }
    *best_score = score;
    best.valid = true;
    best.mode = mode;
    best.matched_color_hex = mixed;
    best.components = hexes
        .iter()
        .enumerate()
        .map(|(index, hex)| Component {
            color_hex: hex.clone(),
            base_color: String::new(),
            ratio: ratios[index],
            filament_index: indices.get(index).copied().unwrap_or(0),
        })
        .collect();
}

pub fn recommend_from_physical_filaments(
    target: Rgb,
    physical_filaments: &[PhysicalFilament],
    preferred_material_type: &str,
) -> Result {
    let mut candidates: Vec<PhysicalFilament> = physical_filaments
        .iter()
        .filter(|filament| {
            !filament.is_mixed
                && hex_to_rgb(&filament.color_hex).is_some()
                && (preferred_material_type.is_empty()
                    || material_matches(&filament.material_type, preferred_material_type))
        })
        .cloned()
        .collect();
    let target_hex = rgb_to_hex(target);
    for candidate in &candidates {
        if let Some(rgb) = hex_to_rgb(&candidate.color_hex) {
            if rgb_to_hex(rgb) == target_hex {
                return Result {
                    valid: true,
                    mode: Mode::MaterialList,
                    matched_color_hex: candidate.color_hex.clone(),
                    components: vec![Component {
                        color_hex: candidate.color_hex.clone(),
                        base_color: String::new(),
                        ratio: 100,
                        filament_index: candidate.filament_index,
                    }],
                };
            }
        }
    }
    if candidates.len() < 2 {
        candidates = physical_filaments.to_vec();
    }
    candidates.retain(|filament| !filament.is_mixed && hex_to_rgb(&filament.color_hex).is_some());
    if candidates.len() > 8 {
        let target_lab = rgb_to_lab(target);
        candidates.sort_by(|a, b| {
            let a_lab = rgb_to_lab(hex_to_rgb(&a.color_hex).unwrap_or_default());
            let b_lab = rgb_to_lab(hex_to_rgb(&b.color_hex).unwrap_or_default());
            delta_e76(target_lab, a_lab).total_cmp(&delta_e76(target_lab, b_lab))
        });
        candidates.truncate(8);
    }
    let mut best = Result::default();
    let mut best_score = f64::MAX;
    for i in 0..candidates.len() {
        for j in i + 1..candidates.len() {
            let hexes = vec![
                candidates[i].color_hex.clone(),
                candidates[j].color_hex.clone(),
            ];
            let indices = vec![candidates[i].filament_index, candidates[j].filament_index];
            for ratios in ratio_grid(2) {
                evaluate_candidate(
                    target,
                    &hexes,
                    &ratios,
                    &indices,
                    Mode::MaterialList,
                    &mut best_score,
                    &mut best,
                );
            }
            for k in j + 1..candidates.len() {
                let hexes3 = vec![
                    candidates[i].color_hex.clone(),
                    candidates[j].color_hex.clone(),
                    candidates[k].color_hex.clone(),
                ];
                let indices3 = vec![
                    candidates[i].filament_index,
                    candidates[j].filament_index,
                    candidates[k].filament_index,
                ];
                for ratios in ratio_grid(3) {
                    evaluate_candidate(
                        target,
                        &hexes3,
                        &ratios,
                        &indices3,
                        Mode::MaterialList,
                        &mut best_score,
                        &mut best,
                    );
                }
            }
        }
    }
    best
}

fn parse_mode(mode: &str) -> Mode {
    if mode == "RYBW" || mode == "RGBY" {
        Mode::Rybw
    } else {
        Mode::Cmyw
    }
}

pub fn lookup_standard_recipe(target: Rgb, mode: Mode, preferred_material_type: &str) -> Result {
    let target_lab = rgb_to_lab(target);
    let mut best = Result::default();
    let mut best_score = f64::MAX;
    for pass in 0..2 {
        let require_material_match = pass == 0;
        for entry in measured::standard_entries() {
            if parse_mode(&entry.mode) != mode {
                continue;
            }
            if require_material_match && !material_matches(&entry.material, preferred_material_type)
            {
                continue;
            }
            if !require_material_match
                && !preferred_material_type.is_empty()
                && material_matches(&entry.material, preferred_material_type)
            {
                continue;
            }
            let score = delta_e76(target_lab, entry.lab);
            if score >= best_score {
                continue;
            }
            best_score = score;
            best.valid = true;
            best.mode = mode;
            best.matched_color_hex = entry.hex.clone();
            best.components = entry
                .components
                .iter()
                .zip(&entry.ratios)
                .map(|(component, &ratio)| Component {
                    color_hex: component.rgb.clone(),
                    base_color: component.key.clone(),
                    ratio,
                    filament_index: 0,
                })
                .collect();
        }
        if best.valid {
            break;
        }
    }
    best
}
