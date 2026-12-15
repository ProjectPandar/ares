use super::super::{layers::Schedule, motion::format::ostream};
use crate::ProjectSettings;
use crate::gcode_processor::SliceInfoVectors;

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
