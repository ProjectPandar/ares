use super::super::{layers::Schedule, motion::format::ostream};
use crate::ProjectSettings;
use crate::gcode_processor::{MixedFilamentInfo, SliceInfoVectors};
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

pub(super) fn vectors(
    settings: &ProjectSettings,
    schedule: &Schedule,
    map_len: usize,
) -> SliceInfoVectors {
    let diameters = &settings.project.print.nozzle_diameter.0;
    let mut limits = vec![0u64; map_len];
    // Print.cpp:4913–4946, GCodeProcessor.cpp:2944,3115–3121. Each used slot
    // excludes its first disallowed head. The mask describes at most 32 heads.
    if diameters.len() > 1 {
        let masks = &settings.filament.gcode.filament_printable.0;
        for &id in schedule.tool_ordering.all_extruders() {
            let mask = masks.get(id).unwrap_or(&masks[0]).0 as u32;
            let head = mask.trailing_ones() as usize;
            if head < diameters.len().min(32) {
                limits[id] |= 1 << head;
            }
        }
    }
    // bbs_3mf.cpp:8750–8780 serializes each option at its own width.
    SliceInfoVectors {
        extruder_types: settings
            .printer
            .gcode
            .extruder_type
            .0
            .iter()
            .map(|v| *v as i32)
            .collect(),
        nozzle_volume_types: settings
            .project
            .gcode
            .nozzle_volume_type
            .0
            .iter()
            .map(|v| *v as i32)
            .collect(),
        nozzle_diameters: diameters
            .iter()
            .map(|v| ostream(v.0))
            .collect::<Vec<_>>()
            .join(","),
        limit_filament_maps: limits,
    }
}

pub(super) fn mixed_filaments(
    settings: &ProjectSettings,
    raw: &ProjectSettingsRaw,
    schedule: &Schedule,
) -> Vec<MixedFilamentInfo> {
    // Print.cpp:3785–3793,3805–3814 takes the union across sequential objects.
    let orderings = if schedule.scoped_orderings.is_empty() {
        std::slice::from_ref(&schedule.tool_ordering)
    } else {
        &schedule.scoped_orderings
    };
    let slots = orderings
        .iter()
        .flat_map(|ordering| ordering.used_mixed_filaments.iter().copied())
        .collect::<std::collections::BTreeSet<_>>();
    let filament = &settings.filament.gcode;
    let components = raw.get("filament_mixed_components");
    // PartPlate.cpp:8510–8519 leaves missing entries empty.
    slots
        .into_iter()
        .map(|id| MixedFilamentInfo {
            id: id + 1,
            filament_type: filament
                .filament_type
                .0
                .get(id)
                .cloned()
                .unwrap_or_default(),
            color: filament
                .filament_colour
                .0
                .get(id)
                .cloned()
                .unwrap_or_default(),
            components: components
                .and_then(|values| values.element(id))
                .and_then(RawConfigValue::token)
                .unwrap_or_default(),
        })
        .collect()
}
