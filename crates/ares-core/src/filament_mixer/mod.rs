//! The colour and the stored keys of a two-component mixed filament (`libslic3r/FilamentMixer.cpp`).

mod measured;
mod model;

/// `parse_hex` (`FilamentMixer.cpp:100-108`): `#%02x%02x%02x` of a string of seven or more characters.
fn parse_hex(hex: &str) -> Option<[u8; 3]> {
    let digits = hex.strip_prefix('#')?.get(..6)?;
    let channel = |index: usize| u8::from_str_radix(&digits[2 * index..2 * index + 2], 16).ok();
    Some([channel(0)?, channel(1)?, channel(2)?])
}

fn format_hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// `blend_color_multi` (`FilamentMixer.cpp:124-170`) of two colours: the measured table's colour, else the
/// polynomial blend accumulated pairwise. A colour that does not parse is 128,128,128.
pub(crate) fn blend_color_multi(colours: [&str; 2], weights: [i32; 2]) -> String {
    if let Some(measured) = measured::lookup_measured_blend_color(colours, weights) {
        return measured;
    }
    let mut rgb = [128; 3];
    let mut accumulated = 0;
    for (colour, weight) in colours.into_iter().zip(weights) {
        if weight <= 0 {
            continue;
        }
        let colour = parse_hex(colour).unwrap_or([128; 3]);
        if accumulated == 0 {
            rgb = colour;
            accumulated = weight;
        } else {
            let total = accumulated + weight;
            rgb = model::lerp(rgb, colour, weight as f32 / total as f32);
            accumulated = total;
        }
    }
    if accumulated == 0 {
        return "#000000".to_owned();
    }
    format_hex(rgb)
}

/// `format_mixed_components` (`FilamentMixer.cpp:433-442`).
pub(crate) fn format_mixed_components(components: &[i32]) -> String {
    components
        .iter()
        .map(i32::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

/// `format_mixed_ratios` (`FilamentMixer.cpp:444-459`): `%.4f` of each `float(w) / float(sum)`.
pub(crate) fn format_mixed_ratios(weights: &[i32]) -> String {
    let sum = match weights.iter().sum::<i32>() {
        sum if sum <= 0 => 100,
        sum => sum,
    };
    weights
        .iter()
        .map(|&weight| format!("{:.4}", weight as f32 / sum as f32))
        .collect::<Vec<_>>()
        .join(",")
}
