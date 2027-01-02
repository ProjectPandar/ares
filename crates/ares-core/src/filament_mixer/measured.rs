//! `lookup_measured_blend_color` (`ColorDecomposeRecipe.cpp:377-489`), over the entries
//! `load_standard_entries` (`:138-192`) reads from `resources/filament_mixing/standard_color_recipes.json`.

use std::sync::LazyLock;

use serde::Deserialize;

use super::{format_hex, parse_hex};
use crate::geometry::{fixed_gcc_partial_sort_by, fixed_gcc_sort_by};

// OrcaSlicer 40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19: resources/filament_mixing/standard_color_recipes.json
// sha256 of the inflated text: bb46bea567d4ce4f58a101901eed4369b70c93f23e70118c85e945a979c5965f
const RECIPES_DEFLATE: &[u8] = include_bytes!("data/standard_color_recipes.json.deflate");

#[derive(Deserialize)]
struct Recipes {
    entries: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    source: String,
    components: Vec<Component>,
    ratios: Vec<i32>,
    measured_lab: [f64; 3],
    measured_rgb: String,
}

#[derive(Deserialize)]
struct Component {
    rgb: String,
}

/// One "measured" or "interpolated" entry, with its (colour, ratio) pairs sorted.
struct Recipe {
    pairs: Vec<([u8; 3], i32)>,
    lab: [f64; 3],
    hex: String,
}

struct Anchor {
    ratios: Vec<i32>,
    lab: [f64; 3],
    hex: String,
}

static RECIPES: LazyLock<Vec<Recipe>> = LazyLock::new(|| {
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
            matches!(entry.source.as_str(), "measured" | "interpolated")
                && entry.components.len() >= 2
                && entry.components.len() == entry.ratios.len()
        })
        .map(|entry| {
            let mut pairs: Vec<_> = entry
                .components
                .iter()
                .zip(&entry.ratios)
                .map(|(component, &ratio)| {
                    (parse_hex(&component.rgb).expect("embedded colour"), ratio)
                })
                .collect();
            pairs.sort_unstable();
            Recipe {
                pairs,
                lab: entry.measured_lab,
                hex: entry.measured_rgb,
            }
        })
        .collect()
});

pub(super) fn lookup_measured_blend_color(colours: &[&str], ratios: &[i32]) -> Option<String> {
    let count = colours.len();
    if count < 2 || count != ratios.len() {
        return None;
    }
    // Stage 1: the (colour, ratio) pairs sorted, the ratios normalized to sum 100.
    let mut pairs: Vec<_> = colours
        .iter()
        .zip(ratios)
        .map(|(colour, &ratio)| Some((parse_hex(colour)?, ratio)))
        .collect::<Option<_>>()?;
    pairs.sort_unstable();
    let colours: Vec<[u8; 3]> = pairs.iter().map(|&(colour, _)| colour).collect();
    let mut ratios: Vec<i32> = pairs.into_iter().map(|(_, ratio)| ratio).collect();
    let sum: i32 = ratios.iter().sum();
    if sum > 0 && sum != 100 {
        for ratio in &mut ratios {
            *ratio = (f64::from(*ratio) * 100.0 / f64::from(sum)).round() as i32;
        }
        let new_sum: i32 = ratios.iter().sum();
        if new_sum != 100 {
            let max_value = ratios.iter().copied().max().unwrap_or(0);
            let max_index = ratios
                .iter()
                .position(|ratio| *ratio == max_value)
                .unwrap_or(0);
            ratios[max_index] += 100 - new_sum;
        }
    }
    let out_of_range = if count == 2 {
        ratios.iter().any(|ratio| !(20..=80).contains(ratio))
    } else {
        ratios.iter().any(|&ratio| ratio < 20)
    };
    if out_of_range {
        return None;
    }
    // Stage 2: the anchors of the same colours, in file order; an exact ratio match is the measured colour.
    let mut anchors = Vec::new();
    for recipe in RECIPES.iter().filter(|recipe| {
        recipe
            .pairs
            .iter()
            .map(|&(colour, _)| colour)
            .eq(colours.iter().copied())
    }) {
        let anchor = Anchor {
            ratios: recipe.pairs.iter().map(|&(_, ratio)| ratio).collect(),
            lab: recipe.lab,
            hex: recipe.hex.clone(),
        };
        if anchor.ratios == ratios {
            return Some(anchor.hex);
        }
        anchors.push(anchor);
    }
    if anchors.len() < 2 {
        return None;
    }
    // Stage 3: interpolation in Lab space.
    if count == 2 {
        // 1D linear interpolation along ratio[0].
        fixed_gcc_sort_by(&mut anchors, |a, b| a.ratios[0] < b.ratios[0]);
        let x = f64::from(ratios[0]);
        let mut lo = 0;
        while lo + 2 < anchors.len() && f64::from(anchors[lo + 1].ratios[0]) <= x {
            lo += 1;
        }
        let (first, second) = (&anchors[lo], &anchors[lo + 1]);
        let span = f64::from(second.ratios[0] - first.ratios[0]);
        let t = if span > 0.0 {
            (x - f64::from(first.ratios[0])) / span
        } else {
            0.0
        };
        return Some(lab_to_srgb_hex(std::array::from_fn(|index| {
            first.lab[index] + t * (second.lab[index] - first.lab[index])
        })));
    }
    // 3+ colour: IDW (p=2) with 3 nearest anchors in the (ratio[0], ratio[1]) plane.
    let ra = f64::from(ratios[0]);
    let rb = f64::from(ratios[1]);
    let mut distances: Vec<_> = anchors
        .iter()
        .map(|anchor| {
            let da = ra - f64::from(anchor.ratios[0]);
            let db = rb - f64::from(anchor.ratios[1]);
            (da * da + db * db).sqrt()
        })
        .zip(0..anchors.len())
        .collect();
    for (distance, index) in &distances {
        if *distance == 0.0 {
            return Some(anchors[*index].hex.clone());
        }
    }
    let nearest = 3.min(distances.len());
    fixed_gcc_partial_sort_by(&mut distances, nearest, |a, b| a.0 < b.0);
    let mut sums = [0.0; 3];
    let mut denominator = 0.0;
    for &(distance, index) in &distances[..nearest] {
        let weight = 1.0 / (distance * distance);
        for (sum, value) in sums.iter_mut().zip(anchors[index].lab) {
            *sum += weight * value;
        }
        denominator += weight;
    }
    Some(lab_to_srgb_hex(sums.map(|sum| sum / denominator)))
}

/// `lab_to_srgb_hex` (`ColorDecomposeRecipe.cpp:66-98`): D65 Lab to sRGB, each channel `lround`ed.
fn lab_to_srgb_hex([l, a, b]: [f64; 3]) -> String {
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
