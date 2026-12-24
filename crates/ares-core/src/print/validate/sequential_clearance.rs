//! `Print::sequential_print_clearance_valid` (`Print.cpp:895–1213`).

use crate::{
    BedExcludeVolumeMode, DynamicPrintConfig, ObjectRef, PrintValidationKind, ProcessPrintSequence,
    ProcessTimelapseType, Project, ProjectObject, ProjectSettings, ProjectVolumeType, SliceError,
    Transform3d, WarningLink,
    bed_exclusion::{BedExcludeRegion, get_bed_excluded_regions, model_part_intersects_region},
    geometry::{
        BoundingBox, CoordinateScale, JoinType, Point, Polygon, convex_hull,
        intersection_polygons_paths, offset_paths,
    },
    print::{
        nozzle_diameters::NozzleDiameters,
        object_skirt::{FirstObject, object_skirt_offset},
    },
    project::effective_config::types::BoundedResolvedProjectConfig,
};

struct Instance<'a> {
    object: &'a ProjectObject,
    object_ref: ObjectRef,
    transform: Transform3d,
    hull: Polygon,
    max_z: f64,
    height: f64,
}

impl Instance<'_> {
    fn intersects_collision_volume(&self, regions: &[BedExcludeRegion]) -> bool {
        !regions.is_empty()
            && self
                .object
                .volumes()
                .iter()
                .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
                .any(|volume| {
                    let mesh = volume.mesh();
                    let matrix = self.transform.then(volume.transform());
                    regions.iter().any(|region| {
                        model_part_intersects_region(
                            mesh.vertices(),
                            mesh.triangles(),
                            matrix,
                            region,
                        )
                    })
                })
    }
}

pub(super) fn validate(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
    plate_index: u32,
    is_bbl: bool,
) -> Result<(), SliceError> {
    let settings = &resolved.views.full;
    if settings.process.print.print_sequence != ProcessPrintSequence::ByObject {
        return Ok(());
    }
    let count = project
        .objects()
        .iter()
        .flat_map(|o| o.instances())
        .filter(|instance| instance.is_printable())
        .count();
    if count < 2 {
        return Ok(());
    }
    if settings.process.print.timelapse_type == ProcessTimelapseType::Smooth {
        return Err(SliceError::Validate {
            kind: PrintValidationKind::Generic,
            message:
                "Smooth mode of timelapse is not supported when \"by object\" sequence is enabled."
                    .to_owned(),
            plate_index,
            layer_height: f64::from(settings.process.object.layer_height.0 as f32),
            wall_loops: settings.process.region.wall_loops.0,
            sparse_infill_density: f64::from(
                settings.process.region.sparse_infill_density.0 as f32,
            ),
            validation: Box::new(crate::ValidationData::new(None)),
        });
    }
    if settings.process.gcode.enable_wrapping_detection.0 {
        return Err(SliceError::Validate {
            kind: PrintValidationKind::Generic,
            message: "Clumping detection is not supported when \"by object\" sequence is enabled."
                .to_owned(),
            plate_index,
            layer_height: f64::from(settings.process.object.layer_height.0 as f32),
            wall_loops: settings.process.region.wall_loops.0,
            sparse_infill_density: f64::from(
                settings.process.region.sparse_infill_density.0 as f32,
            ),
            validation: Box::new(crate::ValidationData::new(Some(WarningLink::option(
                "enable_wrapping_detection",
            )))),
        });
    }
    let scale = CoordinateScale::Normal;
    let instances = instances(project, scale)?;
    let short = instances
        .iter()
        .all(|i| i.height < settings.printer.remaining.nozzle_height.0);
    // `Print.cpp:920`: the print's `object_skirt_offset()`.
    let first = resolved.objects.first().map(|first| FirstObject {
        line_width: first.object.line_width,
        support_filament: first.object.support_filament.0,
    });
    let nozzles = NozzleDiameters {
        by_extruder: &settings.project.print.nozzle_diameter,
        filament_map: &resolved.applied_filament_map,
        is_bbl,
    };
    let (skirt, _) = object_skirt_offset(settings, first, short, nozzles)?;
    let radius = settings.printer.remaining.extruder_clearance_radius.0;
    let distance = if short {
        2.0_f64.max(f64::from(skirt)) - 0.1
    } else {
        0.5 * radius + f64::from(skirt) - 0.1
    };
    let (ox, oy) = project.plate_origin();
    let excluded = Polygon::new(
        settings
            .printer
            .remaining
            .bed_exclude_area
            .0
            .iter()
            .map(|p| point(scale, p.x + ox, p.y + oy))
            .collect::<Result<Vec<_>, _>>()?,
    );
    let collision_volumes = shared_collision_volumes(settings, (ox, oy))?;
    let mut inflated = Vec::with_capacity(instances.len());
    let mut messages = Vec::new();
    let mut link: Option<WarningLink> = None;
    for instance in &instances {
        let name = instance.object.name();
        let hull = offset_paths(
            std::slice::from_ref(&instance.hull),
            scale.scaled_delta(distance) as f32,
            JoinType::Round,
            scale.scaled_delta(0.1),
        )
        .map_err(|_| SliceError::InvalidInput("sequential clearance offset failed".to_owned()))?
        .into_iter()
        .next()
        .unwrap_or_else(|| Polygon::new(Vec::new()));
        if intersects(&excluded, &instance.hull)? {
            link = if messages.is_empty() {
                Some(WarningLink::object(instance.object_ref.clone()))
            } else {
                None
            };
            messages.push(format!(
                "{name} is too close to exclusion area. There may be collisions when printing."
            ));
        } else if instance.intersects_collision_volume(&collision_volumes) {
            link = if messages.is_empty() {
                Some(WarningLink::object(instance.object_ref.clone()))
            } else {
                None
            };
            messages.push(format!(
                "{name} intersects a collision volume for extruder 1."
            ));
        }
        for other in &inflated {
            if intersects(other, &hull)? {
                keep_first_link(&mut link, &messages, instance);
                messages.push(format!(
                    "{name} is too close to others, and collisions may be caused."
                ));
                break;
            }
        }
        inflated.push(hull);
    }
    let shrink = scale.scaled_delta(0.5 * radius + f64::from(skirt)) as i64;
    for (index, instance) in instances.iter().enumerate() {
        let mut limit = if index + 1 == instances.len() {
            settings.printer.remaining.printable_height.0
        } else {
            settings
                .printer
                .remaining
                .extruder_clearance_height_to_lid
                .0
        };
        if let Some(bounds) = BoundingBox::from_polygon(&inflated[index]) {
            let min = bounds.min().y() + shrink;
            let max = bounds.max().y() - shrink;
            if inflated[index + 1..].iter().any(|later| {
                BoundingBox::from_polygon(later)
                    .is_some_and(|later| max.min(later.max().y()) > min.max(later.min().y()))
            }) {
                limit = settings
                    .printer
                    .remaining
                    .extruder_clearance_height_to_rod
                    .0;
            }
        }
        if limit < instance.max_z {
            link = if messages.is_empty() {
                Some(WarningLink::object(ObjectRef::from_object(instance.object)))
            } else {
                None
            };
            messages.push(format!(
                "{} is too tall, and collisions will be caused.",
                instance.object.name()
            ));
        }
    }
    if messages.is_empty() {
        return Ok(());
    }
    Err(SliceError::SequentialPrintCollision {
        message: messages.join("\n"),
        plate_index,
        layer_height: f64::from(settings.process.object.layer_height.0 as f32),
        wall_loops: settings.process.region.wall_loops.0,
        sparse_infill_density: f64::from(settings.process.region.sparse_infill_density.0 as f32),
        validation: Box::new(crate::ValidationData::new(link)),
    })
}

fn shared_collision_volumes(
    settings: &ProjectSettings,
    (ox, oy): (f64, f64),
) -> Result<Vec<BedExcludeRegion>, SliceError> {
    let printer = &settings.printer.remaining;
    if printer.bed_exclude_volume_mode != BedExcludeVolumeMode::Shared
        || settings.project.print.nozzle_diameter.0.len() != 1
        || printer.bed_exclude_volumes.0.trim().is_empty()
    {
        return Ok(Vec::new());
    }

    let config = DynamicPrintConfig::new(settings)?;
    let origin = point(CoordinateScale::Normal, ox, oy)?;
    let mut volumes = get_bed_excluded_regions(&config);
    volumes.retain(BedExcludeRegion::is_collision_volume);
    for region in &mut volumes {
        region.polygon = Polygon::new(
            region
                .polygon
                .points()
                .iter()
                .map(|p| Point::new(p.x() + origin.x(), p.y() + origin.y()))
                .collect(),
        );
    }
    Ok(volumes)
}

fn instances(project: &Project, scale: CoordinateScale) -> Result<Vec<Instance<'_>>, SliceError> {
    let mut output = Vec::new();
    for (object, instance) in project.objects().iter().flat_map(|object| {
        object
            .instances()
            .iter()
            .map(move |instance| (object, instance))
    }) {
        if !instance.is_printable() {
            continue;
        }
        let transform = instance.transform();
        let mut points = Vec::new();
        let mut min_z = f64::INFINITY;
        let mut max_z = f64::NEG_INFINITY;
        for volume in object
            .volumes()
            .iter()
            .filter(|v| v.volume_type() == ProjectVolumeType::ModelPart)
        {
            let matrix = transform.then(volume.transform());
            for vertex in volume.mesh().vertices() {
                let p = matrix.transform_point(*vertex);
                points.push(point(scale, p.x, p.y)?);
                min_z = min_z.min(p.z);
                max_z = max_z.max(p.z);
            }
        }
        output.push(Instance {
            object,
            object_ref: ObjectRef::from_instance(object, instance),
            transform,
            hull: Polygon::new(convex_hull(&points)),
            max_z,
            height: max_z - min_z,
        });
    }
    Ok(output)
}

fn point(scale: CoordinateScale, x: f64, y: f64) -> Result<Point, SliceError> {
    let x = scale.checked_scale(x).ok_or_else(|| {
        SliceError::InvalidInput("sequential clearance coordinate out of range".to_owned())
    })?;
    let y = scale.checked_scale(y).ok_or_else(|| {
        SliceError::InvalidInput("sequential clearance coordinate out of range".to_owned())
    })?;
    Ok(Point::new(x, y))
}

fn intersects(first: &Polygon, second: &Polygon) -> Result<bool, SliceError> {
    intersection_polygons_paths(std::slice::from_ref(first), std::slice::from_ref(second))
        .map(|paths| !paths.is_empty())
        .map_err(|_| {
            SliceError::InvalidInput("sequential clearance intersection failed".to_owned())
        })
}

fn keep_first_link(link: &mut Option<WarningLink>, messages: &[String], instance: &Instance<'_>) {
    if messages.is_empty() {
        *link = Some(WarningLink::object(instance.object_ref.clone()));
    }
}
