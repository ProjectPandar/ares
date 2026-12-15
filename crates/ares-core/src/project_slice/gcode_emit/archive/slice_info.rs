use super::super::{layers::Schedule, motion::format::ostream};
use crate::ProjectSettings;
use crate::gcode_processor::{FilamentNozzles, MixedFilamentInfo, SliceInfoVectors};
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;

impl SliceInfoVectors {
    pub(crate) fn diameter_list(&self) -> String {
        self.nozzle_diameters
            .iter()
            .copied()
            .map(ostream)
            .collect::<Vec<_>>()
            .join(",")
    }
}

pub(super) fn vectors(
    traversal: &PreparedPostClassicTraversal,
    schedule: &Schedule,
    map_len: usize,
) -> SliceInfoVectors {
    let settings = &traversal.resolved.views.full;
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
        nozzle_diameters: diameters.iter().map(|v| v.0).collect(),
        has_multi_nozzle_extruder: super::super::tool_ordering::nozzle_count(traversal)
            .iter()
            .any(|&n| n > 1),
        limit_filament_maps: limits,
    }
}

// MultiNozzleUtils.cpp:390–415. Static assignments use the default map,
// including the print-wide result retained for sequential manual prints.
pub(super) fn filament_nozzles(
    traversal: &PreparedPostClassicTraversal,
    schedule: &Schedule,
    clustered: bool,
) -> Vec<FilamentNozzles> {
    let resolved = &traversal.resolved;
    let config = &resolved.views.full.project.gcode;
    let groups = &schedule.tool_ordering.nozzle_groups;
    let (map, offset) = if let Some(manual) = &resolved.manual_nozzle_maps {
        (&manual.nozzles, 0)
    } else if config.filament_map_mode == crate::ProjectFilamentMapMode::Manual && !clustered {
        // ToolOrdering.cpp:1769–1775 converts one-based heads to logical IDs.
        (&config.filament_map, 1)
    } else {
        (&config.filament_nozzle_map, 0)
    };
    map.0
        .iter()
        .map(|slot| {
            let group = usize::try_from(slot.0 - offset)
                .ok()
                .and_then(|id| groups.get(id));
            stamp(group)
        })
        .collect()
}

// bbs_3mf.cpp:759–777. The grouping result supplies logical IDs, even
// when several nozzles belong to the same extruder.
fn stamp<'a>(
    groups: impl IntoIterator<Item = &'a super::super::tool_ordering::NozzleGroup>,
) -> FilamentNozzles {
    let mut ids = Vec::new();
    let mut diameter = None::<f64>;
    let mut volume = None;
    for group in groups {
        ids.push(group.group_id);
        diameter = Some(diameter.map_or(group.diameter, |d| d.min(group.diameter)));
        volume = Some(match volume {
            Some(v) if v != group.volume => crate::NozzleVolumeType::Hybrid as i32,
            _ => group.volume,
        });
    }
    ids.sort_unstable();
    ids.dedup();
    FilamentNozzles {
        group_ids: ids,
        diameter: diameter.unwrap_or_default(),
        volume: volume.map_or("", crate::NozzleVolumeType::name_for_id),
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
