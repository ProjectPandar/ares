//! `Print::sequential_print_clearance_valid` (`Print.cpp:895–1213`).

use crate::{
    ObjectRef, PrintValidationKind, ProcessPrintSequence, ProcessTimelapseType, Project,
    ProjectObject, ProjectVolumeType, SliceError, WarningLink,
    geometry::{
        BoundingBox, CoordinateScale, JoinType, Point, Polygon, fixed_gcc_sort_by,
        intersection_polygons_paths, offset_paths,
    },
    print::{
        nozzle_diameters::NozzleDiameters,
        object_skirt::{FirstObject, object_skirt_offset},
    },
    project::effective_config::types::{BoundedResolvedProjectConfig, ResolvedProjectObject},
};

struct Instance<'a> {
    object: &'a ProjectObject,
    resolved_object: Option<&'a ResolvedProjectObject>,
    object_index: usize,
    instance_index: usize,
    object_ref: ObjectRef,
    hull: Polygon,
    translation: Point,
    max_z: f64,
    height: f64,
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
    let instances = instances(project, resolved);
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
    let exclusion = super::layered_exclusion::prepare(project, resolved, is_bbl)?;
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
        let hull = Polygon::new(
            hull.points()
                .iter()
                .map(|point| {
                    Point::new(
                        point.x() + instance.translation.x(),
                        point.y() + instance.translation.y(),
                    )
                })
                .collect(),
        );
        if let (Some(exclusion), Some(resolved_object)) = (&exclusion, instance.resolved_object)
            && let Some(message) = exclusion.collision_message(
                project,
                resolved,
                resolved_object,
                instance.instance_index,
            )
        {
            link = if messages.is_empty() {
                Some(WarningLink::object(instance.object_ref.clone()))
            } else {
                None
            };
            messages.push(message);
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
    let mut vertical: Vec<(&Instance<'_>, Polygon)> = instances.iter().zip(inflated).collect();
    fixed_gcc_sort_by(&mut vertical, |left, right| {
        left.0.object_index < right.0.object_index
    });
    for (index, (instance, hull)) in vertical.iter().enumerate() {
        let mut limit = if index + 1 == vertical.len() {
            settings.printer.remaining.printable_height.0
        } else {
            settings
                .printer
                .remaining
                .extruder_clearance_height_to_lid
                .0
        };
        if let Some(bounds) = BoundingBox::from_polygon(hull) {
            let min = bounds.min().y() + shrink;
            let max = bounds.max().y() - shrink;
            if vertical[index + 1..].iter().any(|(_, later)| {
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

fn instances<'a>(
    project: &'a Project,
    resolved: &'a BoundedResolvedProjectConfig,
) -> Vec<Instance<'a>> {
    let mut output = Vec::new();
    for resolved_object in &resolved.objects {
        let object_index = resolved_object.source_object_index;
        let object = &project.objects()[object_index];
        for print_object in &resolved_object.print_objects {
            for &instance_index in &print_object.instance_indices {
                let instance = &object.instances()[instance_index];
                let transform = instance.transform();
                let offset = transform.as_matrix();
                let scale = CoordinateScale::Normal;
                let translation = Point::new(
                    scale.scaled_delta(offset[0][3]) as i64,
                    scale.scaled_delta(offset[1][3]) as i64,
                );
                let (min_z, max_z) = z_range(object, transform);
                output.push(Instance {
                    object,
                    resolved_object: Some(resolved_object),
                    object_index,
                    instance_index,
                    object_ref: ObjectRef::from_instance(object, instance),
                    hull: crate::plater::convex_hull_2d(
                        object,
                        crate::plater::instance_hull_frame(transform),
                    ),
                    translation,
                    max_z,
                    height: max_z - min_z,
                });
            }
        }
    }
    output
}
fn z_range(object: &ProjectObject, transform: crate::project::Transform3d) -> (f64, f64) {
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
            min_z = min_z.min(p.z);
            max_z = max_z.max(p.z);
        }
    }
    (min_z, max_z)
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
