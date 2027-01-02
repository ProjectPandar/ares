//! The colour and the stored keys of a two-component mixed filament (`libslic3r/FilamentMixer.cpp`).

mod decompose;
mod measured;
mod model;

/// `parse_hex` (`FilamentMixer.cpp:100-108`): `#%02x%02x%02x` of a string of seven or more characters.
fn parse_hex(hex: &str) -> Option<[u8; 3]> {
    let digits = hex.strip_prefix('#')?.get(..6)?;
    let channel = |index: usize| u8::from_str_radix(&digits[2 * index..2 * index + 2], 16).ok();
    Some([channel(0)?, channel(1)?, channel(2)?])
}

pub(super) fn format_hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// `blend_color_multi` (`FilamentMixer.cpp:124-170`): the measured table's colour, else the
/// polynomial blend accumulated pairwise. A colour that does not parse is 128,128,128.
pub(crate) fn blend_color_multi(colours: &[&str], weights: &[i32]) -> String {
    if colours.len() >= 2 && colours.len() == weights.len() {
        let names: Vec<String> = colours.iter().map(|colour| (*colour).to_owned()).collect();
        if let Some(measured) = measured::lookup_measured_blend_color(&names, weights) {
            return measured;
        }
    }
    if colours.is_empty() {
        return "#000000".to_owned();
    }
    if colours.len() == 1 {
        return format_hex(parse_hex(colours[0]).unwrap_or([128; 3]));
    }
    let mut rgb = [128; 3];
    let mut accumulated = 0;
    for (colour, &weight) in colours.iter().zip(weights) {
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
        "#000000".to_owned()
    } else {
        format_hex(rgb)
    }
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

/// `OrcaSlicer.cpp:4229-4240`: first mixed slot past the loaded filament count.
pub(crate) fn first_mixed_slot_without_own_filament(
    is_mixed: &[bool],
    filament_count: usize,
) -> Option<usize> {
    is_mixed
        .iter()
        .enumerate()
        .skip(filament_count)
        .find_map(|(slot, &mixed)| mixed.then_some(slot))
}

/// `FilamentMixer.cpp:493-518`: zero-based mixed slots with missing, too few,
/// or out-of-range physical component references.
pub(crate) fn check_mixed_filament_integrity(
    is_mixed: &[bool],
    components: &[String],
    num_physical: usize,
) -> Vec<usize> {
    let mut broken = Vec::new();
    for (slot, &mixed) in is_mixed.iter().enumerate() {
        if !mixed {
            continue;
        }
        let Some(text) = components.get(slot).filter(|text| !text.is_empty()) else {
            broken.push(slot);
            continue;
        };
        let parsed =
            crate::project_slice::gcode_emit::wipe_tower::estimate::parse_mixed_components(text);
        if parsed.len() < 2
            || parsed
                .iter()
                .any(|&component| component < 1 || component as usize > num_physical)
        {
            broken.push(slot);
        }
    }
    broken
}

/// `FilamentMixer.cpp:584-613`: zero-based mixed slots whose components mix types.
pub(crate) fn check_mixed_filament_type_consistency(
    is_mixed: &[bool],
    components: &[String],
    filament_types: &[String],
) -> Vec<usize> {
    let mut mismatched = Vec::new();
    for (slot, &mixed) in is_mixed.iter().enumerate() {
        if !mixed {
            continue;
        }
        let Some(text) = components.get(slot) else {
            continue;
        };
        if text.is_empty() {
            continue;
        }
        let parsed =
            crate::project_slice::gcode_emit::wipe_tower::estimate::parse_mixed_components(text);
        if parsed.len() < 2 {
            continue;
        }
        let mut reference: Option<&str> = None;
        let mut mismatch = false;
        for component in parsed {
            if component == 0 {
                continue;
            }
            let index = (component - 1) as usize;
            let Some(kind) = filament_types.get(index) else {
                continue;
            };
            match reference {
                None => reference = Some(kind),
                Some(reference) if kind != reference => {
                    mismatch = true;
                    break;
                }
                _ => {}
            }
        }
        if mismatch {
            mismatched.push(slot);
        }
    }
    mismatched
}
pub use decompose::{
    Component as ColorDecomposeComponent, Mode as ColorDecomposeMode,
    PhysicalFilament as ColorDecomposePhysicalFilament, Result as ColorDecomposeResult,
    Rgb as ColorDecomposeRgb, hex_to_rgb as color_decompose_hex_to_rgb, lookup_standard_recipe,
    recommend_from_physical_filaments, rgb_to_hex as color_decompose_rgb_to_hex,
};
