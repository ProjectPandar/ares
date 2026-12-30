//! `filament_mixer::lerp` (`FilamentMixerModel.hpp:732-804`), a degree-4 polynomial over both colours and the
//! ratio, with the header's tables in `data/poly_coefficients.txt.deflate`.
//! Source OrcaSlicer 40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19:
//! src/libslic3r/FilamentMixerModel.hpp:55-730; inflated text SHA-256
//! 706c1232744464b429beffeb9278ef4df515935de9ad18424947c7b674aefce9.

use std::sync::LazyLock;

struct Model {
    /// `POWERS[i]` and `COEF[i]`, one row per feature.
    features: Vec<([u8; 7], [f64; 3])>,
    intercept: [f64; 3],
}

static MODEL: LazyLock<Model> = LazyLock::new(|| {
    let coefficients = String::from_utf8(
        miniz_oxide::inflate::decompress_to_vec(include_bytes!(
            "data/poly_coefficients.txt.deflate"
        ))
        .expect("bundled poly coefficient deflate stream is valid"),
    )
    .expect("bundled poly coefficients are UTF-8");
    let mut rows = coefficients
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(|line| line.split_ascii_whitespace().collect::<Vec<_>>());
    let intercept = rows.next_back().expect("embedded intercept row");
    let number = |text: &str| text.parse::<f64>().expect("embedded coefficient");
    Model {
        features: rows
            .map(|row| {
                (
                    std::array::from_fn(|j| row[j].parse().expect("embedded power")),
                    std::array::from_fn(|c| number(row[7 + c])),
                )
            })
            .collect(),
        intercept: std::array::from_fn(|c| number(intercept[c])),
    }
});

/// The blend of `first` and `second` at `t` (0 is `first`), each channel truncated and clamped to 0..255.
pub(super) fn lerp(first: [u8; 3], second: [u8; 3], t: f32) -> [u8; 3] {
    if t <= 0.0 {
        return first;
    }
    if t >= 1.0 {
        return second;
    }
    let [r1, g1, b1] = first.map(f64::from);
    let [r2, g2, b2] = second.map(f64::from);
    let x = [r1, g1, b1, r2, g2, b2, f64::from(t)];
    // compute_poly_features (:732-748): each power by repeated multiplication.
    let features: Vec<f64> = MODEL
        .features
        .iter()
        .map(|(powers, _)| {
            x.iter().zip(powers).fold(1.0, |value, (&base, &power)| {
                if power == 0 {
                    return value;
                }
                value * (0..power).fold(1.0, |product, _| product * base)
            })
        })
        .collect();
    std::array::from_fn(|c| {
        let sum = features
            .iter()
            .zip(&MODEL.features)
            .fold(MODEL.intercept[c], |sum, (feature, (_, coef))| {
                sum + feature * coef[c]
            });
        (sum as i32).clamp(0, 255) as u8
    })
}
