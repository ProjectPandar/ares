//! `colliding_bed_exclusion` (`Print.cpp:170-216`) on the layered path
//! (`layered_print_cleareance_valid`, `Print.cpp:1625-1638`): legacy
//! keep-outs and per-extruder collision volumes, first hit returns.

use crate::{
    DynamicPrintConfig, ProcessPrintSequence, Project, ProjectFilamentMapMode, ProjectObject,
    ProjectSettings, ProjectVolumeType, SliceError,
    bed_exclusion::{
        BedExcludeRegion, ExclusionFilamentMap, bed_exclusion_extruder_for_filament,
        get_bed_excluded_regions_by_extruder, model_part_intersects_region,
    },
    geometry::{CoordinateScale, Point, Polygon},
    project::{
        effective_config::{
            types::BoundedResolvedProjectConfig,
            usage::{append_object_filaments, object_usage_input},
        },
        raw_settings::RawConfigValue,
    },
    project_slice::gcode_emit::wipe_tower_estimate::expand_mixed_filaments,
};

pub(super) fn validate(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    plate_index: u32,
    is_bbl: bool,
) -> Result<(), SliceError> {
    let settings = &resolved.views.full;
    if settings.process.print.print_sequence != ProcessPrintSequence::ByLayer {
        return Ok(());
    }
    let config = DynamicPrintConfig::new(settings)?;
    let mut groups = get_bed_excluded_regions_by_extruder(&config);
    if groups.is_empty() {
        return Ok(());
    }
    let (ox, oy) = project.plate_origin();
    let origin = point(ox, oy)?;
    for group in &mut groups {
        for region in group {
            region.polygon = Polygon::new(
                region
                    .polygon
                    .points()
                    .iter()
                    .map(|p| Point::new(p.x() + origin.x(), p.y() + origin.y()))
                    .collect(),
            );
        }
    }
    let mode = settings.project.gcode.filament_map_mode;
    let automatic = !matches!(
        mode,
        ProjectFilamentMapMode::Manual | ProjectFilamentMapMode::NozzleManual
    );
    if automatic && is_bbl {
        validate_auto(project, resolved, &groups, plate_index)
    } else {
        validate_per_filament(project, resolved, &groups, is_bbl, plate_index)
    }
}

fn validate_auto(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    groups: &[Vec<BedExcludeRegion>],
    plate_index: u32,
) -> Result<(), SliceError> {
    let settings = &resolved.views.full;
    for object in &resolved.objects {
        let source = &project.objects()[object.source_object_index];
        for index in object
            .print_objects
            .iter()
            .flat_map(|print_object| &print_object.instance_indices)
        {
            let instance = &source.instances()[*index];
            if intersects_any(source, instance.transform(), &groups[0], false) {
                return Err(message(
                    settings,
                    plate_index,
                    &format!(
                        "{} is too close to exclusion area. There may be collisions when printing.\n",
                        source.name()
                    ),
                ));
            }
            if groups
                .iter()
                .all(|group| intersects_any(source, instance.transform(), group, true))
            {
                return Err(message(
                    settings,
                    plate_index,
                    &format!(
                        "{} intersects collision volumes for every available extruder.\n",
                        source.name()
                    ),
                ));
            }
        }
    }
    Ok(())
}

fn validate_per_filament(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    groups: &[Vec<BedExcludeRegion>],
    is_bbl: bool,
    plate_index: u32,
) -> Result<(), SliceError> {
    let settings = &resolved.views.full;
    let configured: Vec<i32> = resolved
        .applied_filament_map
        .0
        .iter()
        .map(|slot| slot.0)
        .collect();
    let map = ExclusionFilamentMap {
        configured: &configured,
        mode: settings.project.gcode.filament_map_mode,
        is_bambu: is_bbl,
        automatic_map_resolved: true,
    };
    let raw = &project.documents().project_settings_raw;
    let mixed: Vec<bool> = tokens(raw.get("filament_is_mixed"))
        .map(|flag| matches!(flag.as_str(), "1" | "true"))
        .collect();
    let components: Vec<String> = raw.get("filament_mixed_components").map_or_else(
        || vec![String::new()],
        |value| tokens(Some(value)).collect(),
    );
    for object in &resolved.objects {
        let source = &project.objects()[object.source_object_index];
        let input = object_usage_input(source, object);
        let mut filaments = Vec::new();
        append_object_filaments(&mut filaments, &input, false);
        let extruders: Vec<u32> = filaments.iter().map(|&filament| filament as u32).collect();
        let filaments: Vec<usize> = expand_mixed_filaments(&extruders, &mixed, &components)
            .into_iter()
            .map(|filament| filament as usize)
            .collect();
        for index in object
            .print_objects
            .iter()
            .flat_map(|print_object| &print_object.instance_indices)
        {
            let instance = &source.instances()[*index];
            if intersects_any(source, instance.transform(), &groups[0], false) {
                return Err(message(
                    settings,
                    plate_index,
                    &format!(
                        "{} is too close to exclusion area. There may be collisions when printing.\n",
                        source.name()
                    ),
                ));
            }
            if let Some(extruder) =
                collision_extruder(source, instance.transform(), &filaments, &map, groups)
            {
                return Err(message(
                    settings,
                    plate_index,
                    &format!(
                        "{} intersects a collision volume for extruder {}.\n",
                        source.name(),
                        extruder
                    ),
                ));
            }
        }
    }
    Ok(())
}

fn collision_extruder(
    object: &ProjectObject,
    transform: crate::Transform3d,
    filaments: &[usize],
    map: &ExclusionFilamentMap<'_>,
    groups: &[Vec<BedExcludeRegion>],
) -> Option<usize> {
    filaments.iter().find_map(|&filament_id| {
        let resolved = bed_exclusion_extruder_for_filament(filament_id, map, groups.len());
        let extruder_id = usize::try_from(resolved).ok()?;
        intersects_any(object, transform, &groups[extruder_id], true).then_some(extruder_id + 1)
    })
}

fn tokens(value: Option<&RawConfigValue>) -> impl Iterator<Item = String> + '_ {
    value.into_iter().flat_map(|value| {
        (0..value.len()).map(move |index| {
            value
                .element(index)
                .and_then(RawConfigValue::token)
                .unwrap_or_default()
        })
    })
}

fn intersects_any(
    object: &ProjectObject,
    transform: crate::Transform3d,
    regions: &[BedExcludeRegion],
    collision_volume: bool,
) -> bool {
    object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        .any(|volume| {
            let mesh = volume.mesh();
            let matrix = transform.then(volume.transform());
            regions.iter().any(|region| {
                region.is_collision_volume() == collision_volume
                    && model_part_intersects_region(
                        mesh.vertices(),
                        mesh.triangles(),
                        matrix,
                        region,
                    )
            })
        })
}

fn point(x: f64, y: f64) -> Result<Point, SliceError> {
    let invalid = || SliceError::InvalidInput("bed exclusion coordinate out of range".into());
    Ok(Point::new(
        CoordinateScale::Normal
            .checked_scale(x)
            .ok_or_else(invalid)?,
        CoordinateScale::Normal
            .checked_scale(y)
            .ok_or_else(invalid)?,
    ))
}

fn message(settings: &ProjectSettings, plate_index: u32, text: &str) -> SliceError {
    SliceError::LayeredPrintCollision {
        message: text.to_owned(),
        plate_index,
        layer_height: f64::from(settings.process.object.layer_height.0 as f32),
        wall_loops: settings.process.region.wall_loops.0,
        sparse_infill_density: f64::from(settings.process.region.sparse_infill_density.0 as f32),
    }
}
