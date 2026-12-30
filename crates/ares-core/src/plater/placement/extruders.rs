//! `construct_extruder_unprintable_error` (`GLCanvas3D.cpp:1927-2028`) from
//! the per-extruder area states.

use std::collections::{BTreeMap, BTreeSet};

use super::text;
use crate::bed_exclusion::{
    ExclusionFilamentMap, bed_exclusion_extruder_for_filament, is_auto_filament_map_mode,
};
use crate::options::{Nullable, ProjectFilamentMapMode};
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use crate::{Project, ProjectSettings};

pub(super) struct ExtruderInputs<'a> {
    pub(super) project: &'a Project,
    pub(super) scene: &'a Project,
    pub(super) settings: &'a ProjectSettings,
    pub(super) is_bbl: bool,
    pub(super) config: &'a DynamicPrintConfig,
    pub(super) source: usize,
    pub(super) extruder_count: usize,
    pub(super) objects_unprintable: &'a BTreeMap<usize, BTreeMap<i32, BTreeSet<i32>>>,
    pub(super) unprintable_by_extruder: &'a [BTreeSet<i32>],
    pub(super) notices: &'a mut super::PlacementNotices,
}

pub(super) fn apply(inputs: ExtruderInputs<'_>) {
    let ExtruderInputs {
        project,
        scene,
        settings,
        is_bbl,
        config,
        source,
        extruder_count,
        objects_unprintable,
        unprintable_by_extruder,
        notices,
    } = inputs;
    let (mode, maps) = real_filament_maps(project, settings, is_bbl, source);
    let (left, right, any) = if is_auto_filament_map_mode(mode) {
        auto_unprintable_names(scene, objects_unprintable, unprintable_by_extruder)
    } else {
        manual_unprintable_names(
            scene,
            UnprintableMapInputs {
                resolved_bbl: is_bbl,
                config,
                maps: &maps,
                mode,
                extruder_count,
                objects_unprintable,
            },
        )
    };
    if !any {
        return;
    }
    let remaining = &settings.printer.remaining;
    let (area, heights) = extruder_geometry(remaining);
    let (left_limit, right_limit) = text::extruder_limits(&area, heights);
    if !left.is_empty() {
        notices.left_extruder_unprintable =
            Some(text::extruder_unprintable(&left, false, &left_limit));
    }
    if !right.is_empty() {
        notices.right_extruder_unprintable =
            Some(text::extruder_unprintable(&right, true, &right_limit));
    }
    if notices.left_extruder_unprintable.is_none() && notices.right_extruder_unprintable.is_none() {
        notices.left_extruder_unprintable = Some(text::EXTRUDER_FALLBACK.to_owned());
    }
}

fn auto_unprintable_names(
    project: &Project,
    objects_unprintable: &BTreeMap<usize, BTreeMap<i32, BTreeSet<i32>>>,
    unprintable_by_extruder: &[BTreeSet<i32>],
) -> (Vec<String>, Vec<String>, bool) {
    let conflict = unprintable_by_extruder.iter().fold(None, |current, set| {
        if set.is_empty() {
            return Some(BTreeSet::new());
        }
        Some(match current {
            None => set.clone(),
            Some(current) => current.intersection(set).copied().collect(),
        })
    });
    let conflict = conflict.unwrap_or_default();
    let any = !conflict.is_empty();
    if !any {
        return (Vec::new(), Vec::new(), false);
    }
    let mut names = Vec::new();
    for (&object_index, extruder_map) in objects_unprintable {
        let any = extruder_map
            .values()
            .any(|filaments| filaments.iter().any(|filament| conflict.contains(filament)));
        if any {
            names.push(project.objects()[object_index].name().to_owned());
        }
    }
    (names.clone(), names, true)
}

struct UnprintableMapInputs<'a> {
    resolved_bbl: bool,
    config: &'a DynamicPrintConfig,
    maps: &'a [i32],
    mode: ProjectFilamentMapMode,
    extruder_count: usize,
    objects_unprintable: &'a BTreeMap<usize, BTreeMap<i32, BTreeSet<i32>>>,
}

fn manual_unprintable_names(
    project: &Project,
    inputs: UnprintableMapInputs<'_>,
) -> (Vec<String>, Vec<String>, bool) {
    let filament_count = inputs.config.option("filament_colour").strings().len();
    let map = ExclusionFilamentMap {
        configured: inputs.maps,
        mode: inputs.mode,
        is_bambu: inputs.resolved_bbl,
        automatic_map_resolved: !inputs.maps.is_empty(),
    };
    let effective: Vec<i32> = if inputs.resolved_bbl {
        inputs.maps.to_vec()
    } else {
        (0..filament_count)
            .map(|slot| {
                let id = bed_exclusion_extruder_for_filament(slot, &map, inputs.extruder_count);
                i32::from(id >= 0) * (id + 1)
            })
            .collect()
    };
    let mut left = Vec::new();
    let mut right = Vec::new();
    let mut any = false;
    for (&object_index, extruder_map) in inputs.objects_unprintable {
        let mut found = (false, false);
        for (&extruder, filaments) in extruder_map {
            for &filament in filaments {
                let slot = usize::try_from(filament - 1).ok();
                let mapped = slot.and_then(|slot| effective.get(slot)) == Some(&extruder);
                found.0 |= mapped && extruder == 1;
                found.1 |= mapped && extruder == 2;
            }
        }
        any |= found.0 || found.1;
        if found.0 || found.1 {
            let name = project.objects()[object_index].name().to_owned();
            if found.0 {
                left.push(name.clone());
            }
            if found.1 {
                right.push(name);
            }
        }
    }
    (left, right, any)
}

fn extruder_geometry(remaining: &crate::PrinterRemainingOptions) -> ([[f64; 4]; 2], [f64; 2]) {
    let areas = &remaining.extruder_printable_area.0;
    let area = if areas.len() == 2 && areas[0].len() == 4 && areas[1].len() == 4 {
        [
            [areas[0][0].x, areas[0][2].x, areas[0][0].y, areas[0][2].y],
            [areas[1][0].x, areas[1][2].x, areas[1][0].y, areas[1][2].y],
        ]
    } else {
        [[0.0; 4]; 2]
    };
    let heights = [0, 1].map(
        |index| match remaining.extruder_printable_height.0.get(index) {
            Some(Nullable::Value(value)) => value.0,
            _ => 0.0,
        },
    );
    (area, heights)
}
fn real_filament_maps(
    project: &Project,
    settings: &ProjectSettings,
    is_bbl: bool,
    source: usize,
) -> (ProjectFilamentMapMode, Vec<i32>) {
    let (own_mode, own_map) = project.plate_filament_map(source);
    let global = &settings.project.gcode;
    let has_own_map = !own_map.is_empty();
    let map = if has_own_map {
        own_map
    } else {
        global.filament_map.0.iter().map(|id| id.0).collect()
    };
    let mode = own_mode.unwrap_or(global.filament_map_mode);
    let mode = if !is_bbl && is_auto_filament_map_mode(mode) {
        ProjectFilamentMapMode::Manual
    } else {
        mode
    };
    (mode, map)
}
