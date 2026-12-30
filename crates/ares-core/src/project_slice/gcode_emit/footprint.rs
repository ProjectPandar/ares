//! Per-instance object geometry for Klipper/Marlin object exclusion and
//! first-layer/timelapse bounds helpers.

use crate::geometry::{CoordinateScale, Point, Polygon, convex_hull};
use crate::project_slice::gcode_emit::{format_processor_float, tags::Tags};
use crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal;
use crate::{Point3d, ProjectInstance, ProjectObject, ProjectVolumeType};

pub(super) type FirstLayerBounds = (f64, f64, f64, f64);

pub(super) use crate::project_slice::extrusion_coverage::covered_by_spacing;
mod islands;
pub(super) use islands::FirstLayerIslands;
pub(super) use islands::support_no_brim;
mod first_layer;
pub(super) use first_layer::{
    export_object_footprint, first_layer_bounds, first_layer_convex_hull, first_layer_object_center,
};

/// `ModelObject::instance_bounding_box` (Model.cpp:1782–1793).
pub(super) fn instance_model_bounds(
    object: &ProjectObject,
    instance: &ProjectInstance,
) -> Option<(Point3d, Point3d)> {
    let instance_transform = instance.transform();
    let mut bounds = None::<(Point3d, Point3d)>;
    for volume in object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
    {
        let transform = instance_transform.then(volume.transform());
        for &vertex in volume.mesh().vertices() {
            let point = transform.transform_point(vertex);
            bounds = Some(match bounds {
                Some((min, max)) => (
                    Point3d::new(min.x.min(point.x), min.y.min(point.y), min.z.min(point.z)),
                    Point3d::new(max.x.max(point.x), max.y.max(point.y), max.z.max(point.z)),
                ),
                None => (point, point),
            });
        }
    }
    bounds
}

/// `PrintApply.cpp:150`, `PrintObject.cpp:110,130`: scale translation and
/// raw model center separately, then add the integer instance shift.
pub(super) fn instance_shift(
    instance: &ProjectInstance,
    center: Point,
    scale: CoordinateScale,
) -> Point {
    let translation = instance
        .transform()
        .transform_point(Point3d::new(0.0, 0.0, 0.0));
    let x = scale
        .checked_scale(translation.x)
        .expect("resolved instance has a scaled X translation");
    let y = scale
        .checked_scale(translation.y)
        .expect("resolved instance has a scaled Y translation");
    Point::new(x + center.x(), y + center.y())
}

pub(super) const EXCLUDE_FLAVORS: [crate::GCodeFlavor; 4] = [
    crate::GCodeFlavor::Klipper,
    crate::GCodeFlavor::MarlinLegacy,
    crate::GCodeFlavor::MarlinFirmware,
    crate::GCodeFlavor::RepRapFirmware,
];

/// One `EXCLUDE_OBJECT_DEFINE` / `M486 S..` record per print instance
/// (`GCode.cpp:8084-8108`).
pub(super) struct InstanceDefinition {
    pub(super) name: String,
    pub(super) unique_id: usize,
    /// `CENTER=.. POLYGON=..` body for Klipper; `None` degenerates to a skip.
    pub(super) klipper_body: Option<String>,
}

struct KlipperOutline {
    scale: CoordinateScale,
    print_origin: (f64, f64),
    tolerance_mm: f64,
}

fn pattern_polygon(points: &[crate::Point2d]) -> Option<String> {
    if points.len() < 3 {
        return None;
    }
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    for point in points {
        min[0] = min[0].min(point.x);
        min[1] = min[1].min(point.y);
        max[0] = max[0].max(point.x);
        max[1] = max[1].max(point.y);
    }
    let corners = [
        [min[0] + 25.0, min[1] + 25.0],
        [max[0] - 25.0, min[1] + 25.0],
        [max[0] - 25.0, max[1] - 25.0],
        [min[0] + 25.0, max[1] - 25.0],
    ];
    let mut polygon = String::from("[");
    for (index, [x, y]) in corners.iter().chain(corners.first()).enumerate() {
        if index != 0 {
            polygon.push(',');
        }
        polygon.push('[');
        polygon.push_str(&super::format_processor_float(*x));
        polygon.push(',');
        polygon.push_str(&super::format_processor_float(*y));
        polygon.push(']');
    }
    polygon.push(']');
    Some(polygon)
}

pub(super) fn definitions(
    traversal: &PreparedPostClassicTraversal,
    print_origin: (f64, f64),
) -> Vec<InstanceDefinition> {
    let scale = traversal.scale;
    let tolerance_mm = traversal
        .resolved
        .views
        .full
        .process
        .print
        .exclude_object_tolerance
        .0;
    let mut unique_id = 0;
    let mut output = Vec::new();
    let outline = KlipperOutline {
        scale,
        print_origin,
        tolerance_mm,
    };
    // Model.cpp:2811-2815 caches each ModelVolume's convex hull once and reuses it.
    let pattern_polygon = if super::calibration::mode(traversal) == crate::CalibMode::PaPattern {
        let points = &traversal
            .resolved
            .views
            .full
            .printer
            .remaining
            .printable_area
            .0;
        pattern_polygon(points)
    } else {
        None
    };
    let mut object_hulls = vec![None::<Vec<Vec<[f32; 3]>>>; traversal.project.objects().len()];
    for object_index in 0..traversal.objects.len() {
        let (resolved, group) = traversal.print_object_config(object_index);
        let object = &traversal.project.objects()[resolved.source_object_index];
        let hulls = object_hulls[resolved.source_object_index]
            .get_or_insert_with(|| model_part_volume_hulls(object));
        for (instance_index, &member) in group.instance_indices.iter().enumerate() {
            let instance = &object.instances()[member];
            output.push(InstanceDefinition {
                name: instance_name(object.name(), object_index as u32, instance_index as u32),
                unique_id,
                klipper_body: klipper_body(
                    object,
                    hulls,
                    instance,
                    &outline,
                    pattern_polygon.as_deref(),
                ),
            });
            unique_id += 1;
        }
    }
    output
}

impl InstanceDefinition {
    pub(super) fn append(&self, output: &mut Vec<u8>, klipper: bool, rrf: bool) {
        let text = if klipper {
            let Some(body) = &self.klipper_body else {
                return;
            };
            format!("EXCLUDE_OBJECT_DEFINE NAME={} {body}\n", self.name)
        } else if rrf {
            // RepRapFirmware takes the object name on the select line
            // (`GCode.cpp:8110-8113`).
            format!("M486 S{} A\"{}\"\nM486 S-1\n", self.unique_id, self.name)
        } else {
            format!("M486 S{}\nM486 A{}\nM486 S-1\n", self.unique_id, self.name)
        };
        output.extend_from_slice(text.as_bytes());
    }
}

/// Start/end label strings for the in-print object markers
/// (`GCode.cpp:5360-5372, 5478-5494`), or `None` when exclusion is disabled.
pub(super) fn in_print_labels(
    traversal: &PreparedPostClassicTraversal,
    object_index: usize,
    copy_index: usize,
) -> (Option<String>, Option<String>) {
    let settings = &traversal.resolved.views.full;
    if !EXCLUDE_FLAVORS.contains(&settings.printer.gcode.gcode_flavor)
        || !settings.process.print.exclude_object.0
        || Tags::of(traversal).is_bbl()
    {
        return (None, None);
    }
    let (resolved, _) = traversal.print_object_config(object_index);
    let object = &traversal.project.objects()[resolved.source_object_index];
    let preceding_instances = (0..object_index)
        .map(|index| {
            traversal
                .print_object_config(index)
                .1
                .instance_indices
                .len()
        })
        .sum::<usize>()
        + copy_index;
    let name = instance_name(object.name(), object_index as u32, copy_index as u32);
    let klipper = settings.printer.gcode.gcode_flavor == crate::GCodeFlavor::Klipper;
    let start = if klipper {
        format!("EXCLUDE_OBJECT_START NAME={name}\n")
    } else {
        format!("M486 S{preceding_instances}\n")
    };
    let end = if klipper {
        format!("EXCLUDE_OBJECT_END NAME={name}\n")
    } else {
        "M486 S-1\n".to_owned()
    };
    (Some(start), Some(end))
}

fn model_part_volume_hulls(object: &ProjectObject) -> Vec<Vec<[f32; 3]>> {
    object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        .map(|volume| {
            volume
                .mesh()
                .convex_hull_3d()
                .map_or_else(Vec::new, |hull| hull.vertices.clone())
        })
        .collect()
}

fn klipper_body(
    object: &ProjectObject,
    volume_hulls: &[Vec<[f32; 3]>],
    instance: &ProjectInstance,
    outline: &KlipperOutline,
    pattern_polygon: Option<&str>,
) -> Option<String> {
    let scale = outline.scale;
    let print_origin = outline.print_origin;
    let tolerance_mm = outline.tolerance_mm;
    let mut min = [f64::INFINITY; 2];
    let mut max = [f64::NEG_INFINITY; 2];
    let mut points = Vec::new();
    for (volume, volume_hull) in object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        .zip(volume_hulls)
    {
        let transform = instance.transform().then(volume.transform());
        // Model.cpp:2818–2837: project the cached 3D hull vertices, truncate
        // projected coordinates and translation separately, and retain their
        // integer sum through hull and simplification.
        let matrix = transform.as_matrix();
        let offset_x = scale.checked_scale(matrix[0][3])?;
        let offset_y = scale.checked_scale(matrix[1][3])?;
        for vertex in volume.mesh().vertices() {
            let rotated_x =
                matrix[0][0] * vertex.x + matrix[0][1] * vertex.y + matrix[0][2] * vertex.z;
            let rotated_y =
                matrix[1][0] * vertex.x + matrix[1][1] * vertex.y + matrix[1][2] * vertex.z;
            // The exclusion center uses the transformed mesh bounds (Model.cpp:1782–1794).
            let transformed = [rotated_x + matrix[0][3], rotated_y + matrix[1][3]];
            for (axis, coordinate) in transformed.into_iter().enumerate() {
                min[axis] = min[axis].min(coordinate);
                max[axis] = max[axis].max(coordinate);
            }
        }
        if volume_hull.is_empty() {
            continue;
        }
        let projected = volume_hull
            .iter()
            .map(|&[x, y, z]| {
                let x = f64::from(x);
                let y = f64::from(y);
                let z = f64::from(z);
                let rotated_x = matrix[0][0] * x + matrix[0][1] * y + matrix[0][2] * z;
                let rotated_y = matrix[1][0] * x + matrix[1][1] * y + matrix[1][2] * z;
                Some(Point::new(
                    scale.checked_scale(rotated_x)?,
                    scale.checked_scale(rotated_y)?,
                ))
            })
            .collect::<Option<Vec<_>>>()?;
        for point in convex_hull(&projected) {
            points.push(Point::new(
                point.x().checked_add(offset_x)?,
                point.y().checked_add(offset_y)?,
            ));
        }
    }
    if points.is_empty() {
        return None;
    }
    let mut hull = Polygon::new(convex_hull(&points));
    // Print.cpp:7128–7132, Polygon.cpp:112–118: scale mm without quantizing,
    // then simplify the closed polygon, not an open chain's fixed endpoints.
    hull.douglas_peucker(scale.scaled_delta(tolerance_mm));
    let hull = hull.into_points();
    if hull.is_empty() {
        return None;
    }
    let unscaled = |point: &Point| [scale.unscale(point.x()), scale.unscale(point.y())];
    // GCode.cpp:11490–11501 and Print.cpp:4548–4558 translate the rendered outline to print space.
    let coordinate = |point: &Point| {
        let [x, y] = unscaled(point);
        format!(
            "[{},{}]",
            format_processor_float(x - print_origin.0),
            format_processor_float(y - print_origin.1)
        )
    };
    let polygon = pattern_polygon.map_or_else(
        || {
            let polygon = hull
                .iter()
                .chain(hull.first())
                .map(coordinate)
                .collect::<Vec<_>>()
                .join(",");
            format!("[{polygon}]")
        },
        str::to_owned,
    );
    Some(format!(
        "CENTER={},{} POLYGON={polygon}",
        format_processor_float((min[0] + max[0]) * 0.5 - print_origin.0),
        format_processor_float((min[1] + max[1]) * 0.5 - print_origin.1),
    ))
}

/// `get_instance_name` (`GCode.cpp:4378-4386`): sanitize the object name,
/// compose `<name>_id_<object>_copy_<instance>`, then sanitize again.
pub(crate) fn instance_name(object_name: &str, object_id: u32, instance_id: u32) -> String {
    let composed = format!(
        "{}_id_{object_id}_copy_{instance_id}",
        sanitize_instance_name(object_name)
    );
    sanitize_instance_name(&composed)
}

/// `sanitize_instance_name` (`GCode.cpp:4364-4375`): collapse runs of
/// printable-special characters into `_`, then strip edge underscores.
fn sanitize_instance_name(name: &str) -> String {
    const SPECIAL: [char; 22] = [
        ' ', '!', '@', '#', '$', '%', '^', '&', '*', '(', ')', '=', '+', '[', ']', '{', '}', ';',
        ':', '"', ',', '\'',
    ];
    let mut output = String::with_capacity(name.len());
    let mut separator = false;
    for character in name.chars() {
        if SPECIAL.contains(&character) {
            if !separator {
                output.push('_');
            }
            separator = true;
        } else {
            separator = false;
            output.push(character);
        }
    }
    // Upstream erases at most one leading and one trailing underscore
    // (`GCode.cpp:4368-4375`).
    let stripped = output.strip_prefix('_').unwrap_or(&output);
    stripped.strip_suffix('_').unwrap_or(stripped).to_owned()
}
