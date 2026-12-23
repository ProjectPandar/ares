use crate::{
    OrcaInt, Project, ProjectObject, ProjectSettings, SliceError, gcode_processor::CustomGCodeType,
    options::bed_exclusion::is_auto_filament_map_mode, plater::volume_extruders,
    project::raw_settings::RawConfigValue,
    project_slice::gcode_emit::wipe_tower_estimate::parse_mixed_components,
};

/// OrcaSlicer.cpp:6676,6724–6736,6891–6907 checks the effective map in both manual modes.
pub(super) fn check(project: &Project) -> Result<(), SliceError> {
    let settings = project.settings();
    let map = &settings.project.gcode;
    let physical_count = settings.project.print.nozzle_diameter.0.len();
    if physical_count <= 1 || is_auto_filament_map_mode(map.filament_map_mode) {
        return Ok(());
    }

    let count = project.cli_filament_count();
    let masks = &settings.filament.gcode.filament_printable.0;
    let rejected = used_filaments(project)
        .into_iter()
        .filter_map(|id| usize::try_from(id).ok()?.checked_sub(1))
        .filter(|&slot| slot < count)
        .any(|slot| {
            let Some((mask, extruder)) = masks.get(slot).zip(map.filament_map.0.get(slot)) else {
                return false;
            };
            // Invalid map entries are handled by the existing map validation.
            (1..=physical_count as i32).contains(&extruder.0)
                && (mask.0 as u32)
                    .checked_shr(extruder.0 as u32 - 1)
                    .unwrap_or(0)
                    & 1
                    == 0
        });
    if rejected {
        return Err(SliceError::FilamentNotSupportedByMappedExtruder {
            plate_index: project.first_plate_id(),
        });
    }
    Ok(())
}

/// PartPlate::get_extruders_under_cli (PartPlate.cpp:3247–3415) before mixed expansion.
pub(super) fn used_slots(project: &Project) -> Vec<i32> {
    let settings = project.settings();
    let mut used = Vec::new();
    for object in project.objects() {
        if object
            .instances()
            .iter()
            .any(|instance| instance.is_printable())
        {
            append_object_filaments(&mut used, object, settings);
        }
    }
    let color_count = settings.filament.gcode.filament_colour.0.len();
    used.extend(
        project
            .curr_plate_custom_gcodes()
            .gcodes
            .into_iter()
            .filter_map(|item| {
                (item.kind == CustomGCodeType::ToolChange && item.extruder as usize <= color_count)
                    .then_some(item.extruder as i32)
            }),
    );
    used.sort_unstable();
    used.dedup();
    used
}

/// PartPlate::get_extruders_under_cli (PartPlate.cpp:3247–3415).
fn used_filaments(project: &Project) -> Vec<i32> {
    let raw = &project.documents().project_settings_raw;
    let mixed = raw.get("filament_is_mixed");
    let components = raw.get("filament_mixed_components");
    used_slots(project)
        .into_iter()
        .flat_map(|id| {
            let token = |values: Option<&RawConfigValue>| {
                let index = usize::try_from(id).ok()?.checked_sub(1)?;
                values?.element(index)?.token()
            };
            if token(mixed).is_some_and(|flag| matches!(flag.as_str(), "1" | "true"))
                && let Some(components) = token(components)
            {
                return parse_mixed_components(&components)
                    .into_iter()
                    .map(|id| id as i32)
                    .collect();
            }
            vec![id]
        })
        .collect()
}

fn append_object_filaments(
    used: &mut Vec<i32>,
    object: &ProjectObject,
    settings: &ProjectSettings,
) {
    for volume in object.volumes() {
        used.extend(volume_extruders(object, volume));
    }
    used.extend(
        object
            .layer_config_ranges()
            .iter()
            .filter_map(|range| range.region_overrides().extruder.map(|id| id.0)),
    );
    let choose =
        |own: Option<OrcaInt>, global: OrcaInt| own.filter(|id| id.0 != 0).unwrap_or(global).0;
    let options = object.object_overrides();
    let global = &settings.process.object;
    let supports = if options.enable_support.is_some() || options.raft_layers.is_some() {
        options.enable_support.is_some_and(|enable| enable.0)
            || options.raft_layers.is_some_and(|layers| layers.0 > 0)
    } else {
        global.enable_support.0 || global.raft_layers.0 > 0
    };
    if supports {
        used.extend([
            choose(options.support_filament, global.support_filament),
            choose(
                options.support_interface_filament,
                global.support_interface_filament,
            ),
        ]);
    }
    let region = object.region_overrides();
    let global = &settings.process.region;
    let wall = |primary: Option<OrcaInt>, secondary| primary.filter(|id| id.0 != 0).or(secondary);
    let global_outer = OrcaInt(choose(
        Some(global.outer_wall_filament_id),
        global.inner_wall_filament_id,
    ));
    let global_inner = OrcaInt(choose(
        Some(global.inner_wall_filament_id),
        global.outer_wall_filament_id,
    ));
    used.extend([
        choose(
            wall(region.outer_wall_filament_id, region.inner_wall_filament_id),
            global_outer,
        ),
        choose(
            wall(region.inner_wall_filament_id, region.outer_wall_filament_id),
            global_inner,
        ),
        choose(
            region.sparse_infill_filament_id,
            global.sparse_infill_filament_id,
        ),
        choose(
            region.internal_solid_filament_id,
            global.internal_solid_filament_id,
        ),
        choose(
            region.top_surface_filament_id,
            global.top_surface_filament_id,
        ),
        choose(
            region.bottom_surface_filament_id,
            global.bottom_surface_filament_id,
        ),
    ]);
}
