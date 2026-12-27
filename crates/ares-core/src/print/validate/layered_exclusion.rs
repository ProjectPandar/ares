//! `colliding_bed_exclusion` (`Print.cpp:170-216`) on the layered path
//! (`layered_print_cleareance_valid`, `Print.cpp:1625-1633`): legacy
//! keep-outs and per-extruder collision volumes, first hit returns.

use crate::{
    DynamicPrintConfig, ObjectRef, Project, ProjectFilamentMapMode, ProjectObject,
    ProjectVolumeType, SliceError, WarningLink,
    bed_exclusion::{
        BedExcludeRegion, ExclusionFilamentMap, bed_exclusion_extruder_for_filament,
        get_bed_excluded_regions_by_extruder, model_part_intersects_region,
    },
    geometry::{CoordinateScale, Point, Polygon},
    project::{
        effective_config::{
            types::{BoundedResolvedProjectConfig, ResolvedProjectObject},
            usage::{append_object_filaments, object_usage_input},
        },
        raw_settings::RawConfigValue,
    },
    project_slice::gcode_emit::wipe_tower_estimate::expand_mixed_filaments,
};

pub(super) struct Exclusion {
    groups: Vec<Vec<BedExcludeRegion>>,
    automatic: bool,
    is_bbl: bool,
}

pub(super) fn prepare(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    is_bbl: bool,
) -> Result<Option<Exclusion>, SliceError> {
    let settings = &resolved.views.full;
    let config = DynamicPrintConfig::new(settings)?;
    let mut groups = get_bed_excluded_regions_by_extruder(&config);
    if groups.is_empty() {
        return Ok(None);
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
    Ok(Some(Exclusion {
        groups,
        automatic,
        is_bbl,
    }))
}

impl Exclusion {
    /// `colliding_bed_exclusion` (`Print.cpp:170-216`), formatted without a
    /// trailing newline so callers (`Print.cpp:954-960` and `:1632`) match
    /// upstream line-ending conventions.
    pub(super) fn collision_message(
        &self,
        project: &Project,
        resolved: &BoundedResolvedProjectConfig,
        object: &ResolvedProjectObject,
        instance_index: usize,
    ) -> Option<String> {
        let settings = &resolved.views.full;
        let source = &project.objects()[object.source_object_index];
        let instance = &source.instances()[instance_index];
        if self.automatic && self.is_bbl {
            if intersects_any(source, instance.transform(), &self.groups[0], false) {
                return Some(format!(
                    "{} is too close to exclusion area. There may be collisions when printing.",
                    source.name()
                ));
            }
            if self
                .groups
                .iter()
                .all(|group| intersects_any(source, instance.transform(), group, true))
            {
                return Some(format!(
                    "{} intersects collision volumes for every available extruder.",
                    source.name()
                ));
            }
            return None;
        }
        let configured: Vec<i32> = resolved
            .applied_filament_map
            .0
            .iter()
            .map(|slot| slot.0)
            .collect();
        let map = ExclusionFilamentMap {
            configured: &configured,
            mode: settings.project.gcode.filament_map_mode,
            is_bambu: self.is_bbl,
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
        let input = object_usage_input(source, object);
        let mut filaments = Vec::new();
        append_object_filaments(
            &mut filaments,
            &input,
            false,
            settings.filament.gcode.filament_diameter.0.len(),
        );
        let extruders: Vec<u32> = filaments.iter().map(|&filament| filament as u32).collect();
        let filaments: Vec<usize> = expand_mixed_filaments(&extruders, &mixed, &components)
            .into_iter()
            .map(|filament| filament as usize)
            .collect();
        if intersects_any(source, instance.transform(), &self.groups[0], false) {
            return Some(format!(
                "{} is too close to exclusion area. There may be collisions when printing.",
                source.name()
            ));
        }
        collision_extruder(source, instance.transform(), &filaments, &map, &self.groups).map(
            |extruder| {
                format!(
                    "{} intersects a collision volume for extruder {}.",
                    source.name(),
                    extruder
                )
            },
        )
    }

    pub(super) fn check(
        &self,
        context: &super::layered_clearance::Context<'_>,
        object: &ResolvedProjectObject,
        instance_index: usize,
    ) -> Result<(), SliceError> {
        let Some(message) =
            self.collision_message(context.project, context.resolved, object, instance_index)
        else {
            return Ok(());
        };
        let source = &context.project.objects()[object.source_object_index];
        let instance = &source.instances()[instance_index];
        let link = WarningLink::object(ObjectRef::from_instance(source, instance));
        Err(super::layered_clearance::collision(
            &context.resolved.views.full,
            context.plate_number,
            &format!("{message}\n"),
            Some(link),
        ))
    }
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
