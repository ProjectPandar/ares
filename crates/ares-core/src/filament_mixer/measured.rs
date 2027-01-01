//! `lookup_measured_blend_color` (`ColorDecomposeRecipe.cpp:377-489`) and the
//! `load_standard_entries` table (`:138-192`).

use std::sync::LazyLock;

use serde::Deserialize;

use super::{format_hex, parse_hex};
use crate::geometry::fixed_gcc_sort_by;

// OrcaSlicer 40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19: resources/filament_mixing/standard_color_recipes.json
// sha256 of the inflated text: bb46bea567d4ce4f58a101901eed4369b70c93f23e70118c85e945a979c5965f
const RECIPES_DEFLATE: &[u8] = include_bytes!("data/standard_color_recipes.json.deflate");

#[derive(Deserialize)]
struct Recipes {
    entries: Vec<RawEntry>,
}

#[derive(Deserialize)]
struct RawEntry {
    mode: String,
    material: String,
    source: String,
    components: Vec<RawComponent>,
    ratios: Vec<i32>,
    measured_lab: [f64; 3],
    measured_rgb: String,
}

#[derive(Deserialize)]
struct RawComponent {
    key: String,
    rgb: String,
}

pub(super) struct StandardComponent {
    pub key: String,
    pub rgb: String,
}

pub(super) struct StandardEntry {
    pub mode: String,
    pub material: String,
    pub source: String,
    pub components: Vec<StandardComponent>,
    pub ratios: Vec<i32>,
    pub lab: [f64; 3],
    pub hex: String,
}

static RECIPES: LazyLock<Vec<StandardEntry>> = LazyLock::new(|| {
    let text = String::from_utf8(
        miniz_oxide::inflate::decompress_to_vec(RECIPES_DEFLATE)
            .expect("bundled standard colour recipes deflate stream is valid"),
    )
    .expect("bundled standard colour recipes are UTF-8");
    let recipes: Recipes = serde_json::from_str(&text).expect("embedded recipe table");
    recipes
        .entries
        .into_iter()
        .filter(|entry| {
            entry.components.len() >= 2
                && entry.components.len() == entry.ratios.len()
                && !entry.measured_rgb.is_empty()
        })
        .map(|entry| StandardEntry {
            mode: entry.mode,
            material: entry.material,
            source: entry.source,
            components: entry
                .components
                .into_iter()
                .map(|component| StandardComponent {
                    key: component.key,
                    rgb: component.rgb,
                })
                .collect(),
            ratios: entry.ratios,
            lab: entry.measured_lab,
            hex: entry.measured_rgb,
        })
        .collect()
});

pub(super) fn standard_entries() -> &'static [StandardEntry] {
    &RECIPES
}

fn normalize_hex(hex: &str) -> Option<String> {
    parse_hex(hex).map(format_hex)
}

/// `lookup_measured_blend_color` (`ColorDecomposeRecipe.cpp:377-489`).
pub(super) fn lookup_measured_blend_color(hexes: &[String], ratios: &[i32]) -> Option<String> {
    if hexes.len() < 2 || hexes.len() != ratios.len() {
        return None;
    }
    let n = hexes.len();
    let mut pairs = Vec::with_capacity(n);
    for (hex, &ratio) in hexes.iter().zip(ratios) {
        pairs.push((normalize_hex(hex)?, ratio));
    }
    pairs.sort_unstable();
    let in_hexes: Vec<String> = pairs.iter().map(|pair| pair.0.clone()).collect();
    let mut in_ratios: Vec<i32> = pairs.iter().map(|pair| pair.1).collect();
    let sum: i32 = in_ratios.iter().sum();
    if sum > 0 && sum != 100 {
        let mut new_sum = 0;
        for ratio in &mut in_ratios {
            *ratio = (f64::from(*ratio) * 100.0 / f64::from(sum)).round() as i32;
            new_sum += *ratio;
        }
        if new_sum != 100 {
            let max_index = in_ratios
                .iter()
                .enumerate()
                .max_by_key(|(index, ratio)| (**ratio, std::cmp::Reverse(*index)))
                .map(|(index, _)| index)
                .unwrap_or(0);
            in_ratios[max_index] += 100 - new_sum;
        }
    }
    let out_of_range = if n == 2 {
        in_ratios.iter().any(|&ratio| !(20..=80).contains(&ratio))
    } else {
        in_ratios.iter().any(|&ratio| ratio < 20)
    };
    if out_of_range {
        return None;
    }
    struct Anchor {
        ratios: Vec<i32>,
        lab: [f64; 3],
        hex: String,
    }
    let mut anchors = Vec::new();
    for entry in RECIPES.iter() {
        if !matches!(entry.source.as_str(), "measured" | "interpolated")
            || entry.components.len() != n
        {
            continue;
        }
        let mut entry_pairs: Vec<(String, i32)> = entry
            .components
            .iter()
            .zip(&entry.ratios)
            .map(|(component, &ratio)| (normalize_hex(&component.rgb).unwrap_or_default(), ratio))
            .collect();
        entry_pairs.sort_unstable();
        if entry_pairs
            .iter()
            .zip(&in_hexes)
            .any(|(pair, hex)| &pair.0 != hex)
        {
            continue;
        }
        let anchor_ratios: Vec<i32> = entry_pairs.iter().map(|pair| pair.1).collect();
        if anchor_ratios == in_ratios {
            return Some(entry.hex.clone());
        }
        anchors.push(Anchor {
            ratios: anchor_ratios,
            lab: entry.lab,
            hex: entry.hex.clone(),
        });
    }
    if anchors.len() < 2 {
        return None;
    }
    if n == 2 {
        fixed_gcc_sort_by(&mut anchors, |a, b| a.ratios[0] < b.ratios[0]);
        let x = f64::from(in_ratios[0]);
        let mut lo = 0;
        while lo + 2 < anchors.len() && f64::from(anchors[lo + 1].ratios[0]) <= x {
            lo += 1;
        }
        let a0 = &anchors[lo];
        let a1 = &anchors[lo + 1];
        let span = f64::from(a1.ratios[0] - a0.ratios[0]);
        let t = if span > 0.0 {
            (x - f64::from(a0.ratios[0])) / span
        } else {
            0.0
        };
        return Some(lab_to_srgb_hex(std::array::from_fn(|index| {
            a0.lab[index] + t * (a1.lab[index] - a0.lab[index])
        })));
    }
    let ra = f64::from(in_ratios[0]);
    let rb = f64::from(in_ratios[1]);
    let mut dists: Vec<(f64, usize)> = anchors
        .iter()
        .enumerate()
        .map(|(index, anchor)| {
            (
                ((ra - f64::from(anchor.ratios[0])).powi(2)
                    + (rb - f64::from(anchor.ratios[1])).powi(2))
                .sqrt(),
                index,
            )
        })
        .collect();
    for (distance, index) in &dists {
        if *distance == 0.0 {
            return Some(anchors[*index].hex.clone());
        }
    }
    let k = 3.min(dists.len());
    fixed_gcc_sort_by(&mut dists, |a, b| a.0 < b.0);
    let (mut num_l, mut num_a, mut num_b, mut den) = (0.0, 0.0, 0.0, 0.0);
    for &(distance, index) in &dists[..k] {
        let weight = 1.0 / (distance * distance);
        let lab = anchors[index].lab;
        num_l += weight * lab[0];
        num_a += weight * lab[1];
        num_b += weight * lab[2];
        den += weight;
    }
    Some(lab_to_srgb_hex([num_l / den, num_a / den, num_b / den]))
}

/// `lab_to_srgb_hex` (`ColorDecomposeRecipe.cpp:66-98`): D65 Lab to sRGB, each channel `lround`ed.
pub(super) fn lab_to_srgb_hex([l, a, b]: [f64; 3]) -> String {
    const EPSILON: f64 = 216.0 / 24389.0;
    const KAPPA: f64 = 24389.0 / 27.0;
    let f_inv = |t: f64| {
        let t3 = t * t * t;
        if t3 > EPSILON {
            t3
        } else {
            (t * 116.0 - 16.0) / KAPPA
        }
    };
    let fy = (l + 16.0) / 116.0;
    let fx = a / 500.0 + fy;
    let fz = fy - b / 200.0;
    let x = 0.95047 * f_inv(fx);
    let y = f_inv(fy);
    let z = 1.08883 * f_inv(fz);
    let linear = [
        3.2406 * x - 1.5372 * y - 0.4986 * z,
        -0.9689 * x + 1.8758 * y + 0.0415 * z,
        0.0557 * x - 0.2040 * y + 1.0570 * z,
    ];
    format_hex(linear.map(|c| {
        let c = c.clamp(0.0, 1.0);
        let gamma = if c <= 0.0031308 {
            12.92 * c
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        ((gamma * 255.0).round() as i32).clamp(0, 255) as u8
    }))
}
