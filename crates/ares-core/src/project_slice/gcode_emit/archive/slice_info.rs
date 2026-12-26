use super::super::{layers::Schedule, motion::format::ostream};
use crate::ProjectSettings;
use crate::gcode_processor::{FilamentNozzles, MixedFilamentInfo, SliceInfoVectors, SliceNozzle};
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;

impl SliceInfoVectors {
    pub(crate) fn configured_diameter(&self, head: usize) -> f64 {
        self.nozzle_diameters
            .get(head)
            .or_else(|| self.nozzle_diameters.first())
            .copied()
            .unwrap_or_default()
    }

    pub(crate) fn configured_volume(&self, head: usize) -> &'static str {
        self.nozzle_volume_types
            .get(head)
            .or_else(|| self.nozzle_volume_types.first())
            .map_or("", |&id| crate::NozzleVolumeType::name_for_id(id))
    }

    pub(crate) fn mapped_nozzle(&self, head: usize) -> SliceNozzle {
        SliceNozzle {
            id: head,
            extruder: head,
            diameter: ostream(self.configured_diameter(head)),
            volume: self.configured_volume(head),
        }
    }

    pub(crate) fn diameter_list(&self) -> String {
        self.nozzle_diameters
            .iter()
            .copied()
            .map(ostream)
            .collect::<Vec<_>>()
            .join(",")
    }
}

pub(super) fn vectors(traversal: &PreparedPostClassicTraversal) -> SliceInfoVectors {
    let settings = &traversal.resolved.views.full;
    let diameters = &settings.project.print.nozzle_diameter.0;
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
        limit_filament_maps: Vec::new(),
    }
}

// Print.cpp:4913–4946, GCodeProcessor.cpp:2944,3115–3121. Each used slot
// excludes its first disallowed head. The mask describes at most 32 heads.
pub(super) fn fill_limits(
    vectors: &mut SliceInfoVectors,
    settings: &ProjectSettings,
    used_filaments: &[usize],
    map_len: usize,
    geometric: &[u64],
) {
    let diameters = &settings.project.print.nozzle_diameter.0;
    let mut limits = vec![0u64; map_len];
    if diameters.len() > 1 {
        let masks = &settings.filament.gcode.filament_printable.0;
        for &id in used_filaments {
            let mask = masks.get(id).unwrap_or(&masks[0]).0 as u32;
            let head = mask.trailing_ones() as usize;
            if head < diameters.len().min(32)
                && let Some(limit) = limits.get_mut(id)
            {
                *limit |= 1u64 << head;
            }
        }
    }
    for (limit, mask) in limits.iter_mut().zip(geometric) {
        *limit |= *mask;
    }
    vectors.limit_filament_maps = limits;
}

// MultiNozzleUtils.cpp:390–415. Dynamic plates collect every nozzle assigned
// to each filament across all layers; static assignments use the default map,
// including the print-wide result retained for sequential manual prints.
pub(super) fn filament_nozzles(
    traversal: &PreparedPostClassicTraversal,
    schedule: &Schedule,
    clustered: bool,
) -> Vec<FilamentNozzles> {
    if let Some(layered) = schedule
        .tool_ordering
        .layered_group
        .as_ref()
        .filter(|group| group.is_dynamic())
    {
        return (0..layered.default_map().len())
            .map(|slot| stamp(layered.nozzles_for_filament(slot)))
            .collect();
    }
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

// MultiNozzleUtils.cpp:269–293,369–375. Use the grouping's used slots,
// including filaments without a measured volume in the processor.
pub(super) fn used_nozzles(
    traversal: &PreparedPostClassicTraversal,
    schedule: &Schedule,
    assignments: &[FilamentNozzles],
    vectors: &SliceInfoVectors,
) -> Option<Vec<SliceNozzle>> {
    let ordering = &schedule.tool_ordering;
    if ordering.nozzle_groups.is_empty() && traversal.resolved.manual_nozzle_maps.is_none() {
        return None;
    }
    let ids = ordering
        .grouped_filaments
        .iter()
        .filter_map(|&slot| assignments.get(slot))
        .flat_map(|n| n.group_ids.iter().copied())
        .collect::<std::collections::BTreeSet<_>>();
    let mut used = Vec::with_capacity(ids.len());
    for id in ids {
        let group = &ordering.nozzle_groups[id];
        // bbs_3mf.cpp:8945–8955 keeps the matching key on clustered printers.
        let diameter = vectors
            .nozzle_diameters
            .get(group.extruder)
            .filter(|_| !vectors.has_multi_nozzle_extruder)
            .map_or_else(|| format!("{:.1}", group.diameter), |&d| ostream(d));
        used.push(SliceNozzle {
            id: group.group_id,
            extruder: group.extruder,
            diameter,
            volume: crate::NozzleVolumeType::name_for_id(group.volume),
        });
    }
    Some(used)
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
