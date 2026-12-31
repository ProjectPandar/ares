use std::collections::BTreeSet;

use crate::{
    OrcaInt, Point3d, Project, ProjectObject, ProjectSettings, ProjectVolumeType, SliceError,
    gcode_processor::CustomGCodeType,
    options::{Nullable, bed_exclusion::is_auto_filament_map_mode},
    plater::volume_extruders,
    project::raw_settings::RawConfigValue,
    project_slice::gcode_emit::wipe_tower_estimate::parse_mixed_components,
};

/// OrcaSlicer.cpp:6676,6724–6736,6891–6907 checks the effective map in both manual modes.
pub(super) fn check(project: &Project, new_extruder_count: usize) -> Result<(), SliceError> {
    let settings = project.settings();
    let map = &settings.project.gcode;
    let physical_count = new_extruder_count;
    if physical_count <= 1 {
        return Ok(());
    }
    let plate_index = project.first_plate_id();
    let unprintable = geometric_unprintables(project, physical_count);
    if is_auto_filament_map_mode(map.filament_map_mode) {
        let mut conflict = BTreeSet::new();
        let mut all_restrict = true;
        for (head, filaments) in unprintable.iter().enumerate() {
            if filaments.is_empty() {
                all_restrict = false;
                break;
            }
            if head == 0 {
                conflict = filaments.clone();
            } else {
                conflict.retain(|id| filaments.contains(id));
            }
        }
        if all_restrict && !conflict.is_empty() {
            return Err(SliceError::FilamentCanNotMap {
                plate_index,
                auto_mode: true,
            });
        }
        return Ok(());
    }
    let clamp = |value: i32| {
        if value < 1 || value > physical_count as i32 {
            1
        } else {
            value
        }
    };
    let fallback = map
        .filament_map
        .0
        .is_empty()
        .then(|| project_filament_map(project));
    let map_values = fallback.as_deref().unwrap_or(&map.filament_map.0);
    for (slot, head) in map_values.iter().enumerate() {
        let head = usize::try_from(clamp(head.0) - 1).unwrap_or(usize::MAX);
        if unprintable
            .get(head)
            .is_some_and(|filaments| filaments.contains(&(slot as i32 + 1)))
        {
            // OrcaSlicer.cpp's inner loop shadows the plate index: it records
            // the filament number (`index + 1`) as plate_index here.
            return Err(SliceError::FilamentCanNotMap {
                plate_index: slot as u32 + 1,
                auto_mode: false,
            });
        }
    }

    let count = project.cli_filament_count();
    let masks = &settings.filament.gcode.filament_printable.0;
    let rejected = used_filaments(project)
        .into_iter()
        .filter_map(|id| usize::try_from(id).ok()?.checked_sub(1))
        .filter(|&slot| slot < count)
        .any(|slot| {
            // OrcaSlicer.cpp:6900 guards only the printable mask length; a used
            // filament missing from a short filament_map does not print.
            let Some(mask) = masks.get(slot) else {
                return false;
            };
            let Some(extruder) = map_values.get(slot) else {
                return true;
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
        return Err(SliceError::FilamentNotSupportedByMappedExtruder { plate_index });
    }
    Ok(())
}
fn project_filament_map(project: &Project) -> Vec<OrcaInt> {
    let Some(value) = project.documents().project_settings_raw.get("filament_map") else {
        return Vec::new();
    };
    (0..value.len())
        .filter_map(|index| value.element(index)?.token()?.trim().parse::<i32>().ok())
        .map(OrcaInt)
        .collect()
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
                    .then_some(item.extruder)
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

/// `OrcaSlicer.cpp:6579,6644-6659`: single-filament objects outside a head's
/// extruder printable bbox cannot use that head.
fn geometric_unprintables(project: &Project, extruder_count: usize) -> Vec<BTreeSet<i32>> {
    let settings = project.settings();
    let printer = &settings.printer.remaining;
    let bed = &printer.printable_area.0;
    let areas = &printer.extruder_printable_area.0;
    let heights = &printer.extruder_printable_height.0;
    let bed_height = printer.printable_height.0;
    let (origin_x, origin_y) = project.plate_origin();
    let mut result = vec![BTreeSet::new(); extruder_count];
    if areas.is_empty() {
        return result;
    }
    let limits: Vec<Option<Limit>> = areas
        .iter()
        .enumerate()
        .map(|(index, area)| {
            let height = heights
                .get(index)
                .and_then(|value| match value {
                    Nullable::Value(value) => Some(value.0),
                    Nullable::Nil => None,
                })
                .unwrap_or(bed_height);
            if *area == *bed && height == bed_height {
                return None;
            }
            let mut min = [f64::INFINITY; 2];
            let mut max = [f64::NEG_INFINITY; 2];
            for point in area {
                min[0] = min[0].min(point.x + origin_x);
                min[1] = min[1].min(point.y + origin_y);
                max[0] = max[0].max(point.x + origin_x);
                max[1] = max[1].max(point.y + origin_y);
            }
            Some(Limit { min, max, height })
        })
        .collect();
    for object in project.objects() {
        let transforms: Vec<_> = object
            .instances()
            .iter()
            .filter(|instance| instance.is_printable())
            .map(|instance| instance.transform())
            .collect();
        if single_object_filament(object).is_none() {
            continue;
        }
        for volume in object
            .volumes()
            .iter()
            .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        {
            let filaments = expand_volume_filaments(project, object, volume);
            for (min, max) in volume_bboxes(volume, &transforms) {
                mark_filaments(&limits, &mut result, &filaments, min, max);
            }
        }
    }
    result
}

fn expand_filament(project: &Project, filament: i32) -> Vec<i32> {
    let raw = &project.documents().project_settings_raw;
    let token = |key: &str| {
        let index = usize::try_from(filament).ok()?.checked_sub(1)?;
        raw.get(key)?.element(index)?.token()
    };
    if token("filament_is_mixed").is_some_and(|flag| matches!(flag.as_str(), "1" | "true"))
        && let Some(components) = token("filament_mixed_components")
    {
        return parse_mixed_components(&components)
            .into_iter()
            .map(|id| id as i32)
            .collect();
    }
    vec![filament]
}

fn expand_volume_filaments(
    project: &Project,
    object: &ProjectObject,
    volume: &crate::ProjectVolume,
) -> Vec<i32> {
    volume_extruders(object, volume)
        .into_iter()
        .flat_map(|filament| expand_filament(project, filament))
        .collect()
}

fn single_object_filament(object: &ProjectObject) -> Option<i32> {
    let mut filaments = BTreeSet::new();
    for volume in object.volumes() {
        filaments.extend(volume_extruders(object, volume));
    }
    (filaments.len() == 1).then(|| *filaments.first().unwrap())
}

fn volume_bboxes(
    volume: &crate::ProjectVolume,
    transforms: &[crate::Transform3d],
) -> Vec<([f64; 3], [f64; 3])> {
    transforms
        .iter()
        .map(|transform| {
            let matrix = transform.then(volume.transform());
            volume
                .mesh()
                .vertices()
                .iter()
                .map(|vertex| {
                    matrix.transform_point(Point3d::new(
                        f64::from(vertex.x as f32),
                        f64::from(vertex.y as f32),
                        f64::from(vertex.z as f32),
                    ))
                })
                .fold(
                    ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
                    |(mut min, mut max), point| {
                        for axis in 0..3 {
                            let value = [point.x, point.y, point.z][axis];
                            min[axis] = min[axis].min(value);
                            max[axis] = max[axis].max(value);
                        }
                        (min, max)
                    },
                )
        })
        .collect()
}

struct Limit {
    min: [f64; 2],
    max: [f64; 2],
    height: f64,
}

fn mark_heads(
    limits: &[Option<Limit>],
    result: &mut [BTreeSet<i32>],
    filament: i32,
    min: [f64; 3],
    max: [f64; 3],
) {
    const EPS: f64 = 1e-4;
    for (head, limit) in limits.iter().enumerate() {
        let Some(limit) = limit else { continue };
        // `BuildVolume.cpp:171-172,503-511`: the extruder bbox ignores the
        // lower Z bound; only X/Y and the upper height limit constrain it.
        let inside = min[0] >= limit.min[0] - EPS
            && max[0] <= limit.max[0] + EPS
            && min[1] >= limit.min[1] - EPS
            && max[1] <= limit.max[1] + EPS
            && max[2] <= limit.height + EPS;
        if !inside && head < result.len() {
            result[head].insert(filament);
        }
    }
}

fn mark_filaments(
    limits: &[Option<Limit>],
    result: &mut [BTreeSet<i32>],
    filaments: &[i32],
    min: [f64; 3],
    max: [f64; 3],
) {
    for &filament in filaments {
        mark_heads(limits, result, filament, min, max);
    }
}
