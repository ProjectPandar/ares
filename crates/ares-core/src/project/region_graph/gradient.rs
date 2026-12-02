use crate::{
    ProcessPrintSequence, ProjectSettings, RegionOptions,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
    project_slice::gcode_emit::wipe_tower_estimate::parse_mixed_components,
};

pub(crate) fn supports_per_part(settings: &ProjectSettings) -> bool {
    let print = &settings.process.print;
    print.enable_mixed_color_sublayer.0
        && print.print_sequence == ProcessPrintSequence::ByLayer
        && !print.enable_prime_tower.0
}

// PrintApply.cpp:2060–2079. Custom curves are outside the linear port.
pub(crate) fn enabled_slots(raw: &ProjectSettingsRaw) -> Vec<i32> {
    let Some(per_part) = raw.get("filament_mixed_gradient_per_part") else {
        return Vec::new();
    };
    let token = |key, index| {
        raw.get(key)
            .and_then(|values| values.element(index))
            .and_then(RawConfigValue::token)
    };
    let enabled = |value: &str| matches!(value, "1" | "true");
    (0..per_part.len())
        .filter(|&index| {
            per_part
                .element(index)
                .and_then(RawConfigValue::token)
                .is_some_and(|value| enabled(&value))
                && token("filament_is_mixed", index).is_some_and(|value| enabled(&value))
                && token("filament_mixed_gradient", index).is_some_and(|value| enabled(&value))
                && token("filament_mixed_gradient_curve", index)
                    .is_none_or(|value| value.is_empty())
                && token("filament_mixed_components", index)
                    .is_some_and(|value| parse_mixed_components(&value).len() == 2)
        })
        .map(|index| (index + 1) as i32)
        .collect()
}

// PrintApply.cpp:1110–1154 counts role references, including repeated slots.
pub(crate) fn qualified_slots(
    slots: &[i32],
    parts: impl Iterator<Item = RegionOptions>,
) -> Vec<i32> {
    if slots.is_empty() {
        return Vec::new();
    }
    let mut counts = vec![0; slots.len()];
    for part in parts {
        for role in roles(&part) {
            if let Ok(index) = slots.binary_search(&role) {
                counts[index] += 1;
            }
        }
    }
    slots
        .iter()
        .copied()
        .zip(counts)
        .filter_map(|(slot, count)| (count >= 2).then_some(slot))
        .collect()
}

pub(crate) fn roles(region: &RegionOptions) -> [i32; 6] {
    [
        region.outer_wall_filament_id.0,
        region.inner_wall_filament_id.0,
        region.sparse_infill_filament_id.0,
        region.internal_solid_filament_id.0,
        region.top_surface_filament_id.0,
        region.bottom_surface_filament_id.0,
    ]
}
