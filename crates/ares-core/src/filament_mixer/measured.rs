//! `lookup_measured_blend_color` (`ColorDecomposeRecipe.cpp:377-489`) for two colours, over the entries
//! `load_standard_entries` (`:138-192`) reads from `resources/filament_mixing/standard_color_recipes.json`.

use std::sync::LazyLock;

use serde::Deserialize;

use super::{format_hex, parse_hex};
use crate::geometry::fixed_gcc_sort_by;

// OrcaSlicer 40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19: resources/filament_mixing/standard_color_recipes.json
// sha256 of the inflated text: bb46bea567d4ce4f58a101901eed4369b70c93f23e70118c85e945a979c5965f
const RECIPES_DEFLATE: &[u8] = include_bytes!("data/standard_color_recipes.json.deflate");

static RECIPES: LazyLock<String> = LazyLock::new(|| {
    String::from_utf8(
        miniz_oxide::inflate::decompress_to_vec(RECIPES_DEFLATE)
            .expect("bundled standard colour recipes deflate stream is valid"),
    )
    .expect("bundled standard colour recipes are UTF-8")
});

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

/// A two-colour "measured" or "interpolated" entry, with its (colour, ratio) pairs sorted.
struct Recipe {
    pairs: [([u8; 3], i32); 2],
    lab: [f64; 3],
    hex: String,
}

static RECIPES_OF_TWO: LazyLock<Vec<Recipe>> = LazyLock::new(|| {
    let recipes: Recipes = serde_json::from_str(&RECIPES).expect("embedded recipe table");
    recipes
        .entries
        .into_iter()
        .filter(|entry| {
            matches!(entry.source.as_str(), "measured" | "interpolated")
                && entry.components.len() == 2
                && entry.ratios.len() == 2
        })
        .map(|entry| {
            let mut pairs = [0, 1].map(|index| {
                let colour = parse_hex(&entry.components[index].rgb).expect("embedded colour");
                (colour, entry.ratios[index])
            });
            pairs.sort_unstable();
            Recipe {
                pairs,
                lab: entry.measured_lab,
                hex: entry.measured_rgb,
            }
        })
        .collect()
});

pub(super) fn lookup_measured_blend_color(colours: [&str; 2], ratios: [i32; 2]) -> Option<String> {
    // Stage 1: the (colour, ratio) pairs sorted, the ratios normalized to sum 100.
    let mut pairs = [
        (parse_hex(colours[0])?, ratios[0]),
        (parse_hex(colours[1])?, ratios[1]),
    ];
    pairs.sort_unstable();
    let colours = pairs.map(|(colour, _)| colour);
    let mut ratios = pairs.map(|(_, ratio)| ratio);
    let sum = ratios[0] + ratios[1];
    if sum > 0 && sum != 100 {
        ratios = ratios.map(|ratio| (f64::from(ratio) * 100.0 / f64::from(sum)).round() as i32);
        let error = 100 - ratios[0] - ratios[1];
        ratios[usize::from(ratios[1] > ratios[0])] += error;
    }
    if ratios.iter().any(|ratio| !(20..=80).contains(ratio)) {
        return None;
    }
    // Stage 2: the anchors of the same colours, in file order; an exact ratio match is the measured colour.
    let mut anchors = Vec::new();
    for recipe in RECIPES_OF_TWO
        .iter()
        .filter(|recipe| recipe.pairs.map(|(colour, _)| colour) == colours)
    {
        let anchor = recipe.pairs.map(|(_, ratio)| ratio);
        if anchor == ratios {
            return Some(recipe.hex.clone());
        }
        anchors.push((anchor[0], recipe.lab));
    }
    if anchors.len() < 2 {
        return None;
    }
    // Stage 3: Lab interpolation along the first ratio, the anchors in std::sort's order.
    fixed_gcc_sort_by(&mut anchors, |a, b| a.0 < b.0);
    let x = f64::from(ratios[0]);
    let mut lo = 0;
    while lo + 2 < anchors.len() && f64::from(anchors[lo + 1].0) <= x {
        lo += 1;
    }
    let ((r0, lab0), (r1, lab1)) = (anchors[lo], anchors[lo + 1]);
    let span = f64::from(r1 - r0);
    let t = if span > 0.0 {
        (x - f64::from(r0)) / span
    } else {
        0.0
    };
    Some(lab_to_srgb_hex(std::array::from_fn(|index| {
        lab0[index] + t * (lab1[index] - lab0[index])
    })))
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
