//! `project_used_filament_slots` (`PublishSettingsDialog.cpp:383-484`): the slots the dialog offers.

use std::collections::BTreeSet;

use crate::gcode_processor::CustomGCodeType;
use crate::project::raw_settings::RawConfigValue;
use crate::project_slice::gcode_emit::wipe_tower::estimate::{
    expand_mixed_filaments, has_any_mixed_filament,
};
use crate::{OrcaInt, Project, ProjectObject, ProjectSettings};

fn choose(own: Option<OrcaInt>, global: OrcaInt) -> i32 {
    own.filter(|id| id.0 != 0).unwrap_or(global).0
}

fn add(used: &mut BTreeSet<usize>, id: i32) {
    if id > 0 {
        used.insert(id as usize - 1);
    }
}

fn append_object(used: &mut BTreeSet<usize>, object: &ProjectObject, settings: &ProjectSettings) {
    for volume in object.volumes() {
        for id in crate::plater::volume_extruders(object, volume) {
            add(used, id);
        }
    }
    for range in object.layer_config_ranges() {
        if let Some(extruder) = range.region_overrides().extruder {
            add(used, extruder.0);
        }
    }
    let options = object.object_overrides();
    let global = &settings.process.object;
    let supports = if options.enable_support.is_some() || options.raft_layers.is_some() {
        options.enable_support.is_some_and(|enable| enable.0)
            || options.raft_layers.is_some_and(|layers| layers.0 > 0)
    } else {
        global.enable_support.0 || global.raft_layers.0 > 0
    };
    if supports {
        add(
            used,
            choose(
                options.support_interface_filament,
                global.support_interface_filament,
            ),
        );
        add(
            used,
            choose(options.support_filament, global.support_filament),
        );
    }
    let region = object.region_overrides();
    let global = &settings.process.region;
    let wall = |primary: Option<OrcaInt>, secondary| primary.filter(|id| id.0 != 0).or(secondary);
    let global_outer = choose(
        Some(global.outer_wall_filament_id),
        global.inner_wall_filament_id,
    );
    let global_inner = choose(
        Some(global.inner_wall_filament_id),
        global.outer_wall_filament_id,
    );
    add(
        used,
        choose(
            wall(region.outer_wall_filament_id, region.inner_wall_filament_id),
            OrcaInt(global_outer),
        ),
    );
    add(
        used,
        choose(
            wall(region.inner_wall_filament_id, region.outer_wall_filament_id),
            OrcaInt(global_inner),
        ),
    );
    add(
        used,
        choose(
            region.sparse_infill_filament_id,
            global.sparse_infill_filament_id,
        ),
    );
    add(
        used,
        choose(
            region.internal_solid_filament_id,
            global.internal_solid_filament_id,
        ),
    );
    let internal_solid = choose(
        region.internal_solid_filament_id,
        global.internal_solid_filament_id,
    );
    add(
        used,
        choose(
            region
                .top_surface_filament_id
                .or(region.internal_solid_filament_id),
            if internal_solid != 0 {
                OrcaInt(internal_solid)
            } else {
                global.top_surface_filament_id
            },
        ),
    );
    add(
        used,
        choose(
            region
                .bottom_surface_filament_id
                .or(region.internal_solid_filament_id),
            if internal_solid != 0 {
                OrcaInt(internal_solid)
            } else {
                global.bottom_surface_filament_id
            },
        ),
    );
}

/// Zero-based used slots, with mixed slots expanded to their components and kept (`PublishSettingsDialog.cpp:383-484`).
pub fn publish_used_filament_slots(project: &Project) -> Vec<usize> {
    if project.objects().is_empty() {
        return Vec::new();
    }
    let settings = project.settings();
    let mut used = BTreeSet::new();
    for object in project.objects() {
        append_object(&mut used, object, settings);
    }
    for info in project.plates_custom_gcodes().values() {
        for item in &info.gcodes {
            if item.kind == CustomGCodeType::ToolChange {
                add(&mut used, item.extruder);
            }
        }
    }
    let raw = &project.documents().project_settings_raw;
    let flags: Vec<bool> = raw
        .get("filament_is_mixed")
        .map(|value| {
            (0..value.len())
                .map(|index| {
                    value
                        .element(index)
                        .and_then(RawConfigValue::token)
                        .is_some_and(|flag| matches!(flag.as_str(), "1" | "true"))
                })
                .collect()
        })
        .unwrap_or_default();
    if !has_any_mixed_filament(&flags) {
        return used.into_iter().collect();
    }
    let components: Vec<String> = raw
        .get("filament_mixed_components")
        .map(|value| {
            (0..value.len())
                .map(|index| {
                    value
                        .element(index)
                        .and_then(RawConfigValue::token)
                        .unwrap_or_default()
                })
                .collect()
        })
        .unwrap_or_default();
    let raw_used: Vec<u32> = used.iter().map(|slot| *slot as u32).collect();
    let expanded = expand_mixed_filaments(&raw_used, &flags, &components);
    let mut result: BTreeSet<usize> = expanded.into_iter().map(|slot| slot as usize).collect();
    for slot in used {
        if flags.get(slot) == Some(&true) {
            result.insert(slot);
        }
    }
    result.into_iter().collect()
}
