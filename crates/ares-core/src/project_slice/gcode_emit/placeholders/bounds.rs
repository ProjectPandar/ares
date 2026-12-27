use crate::{
    SliceError,
    geometry::{CoordinateScale, Point, Polygon, intersection_pl, union_polygons_paths},
    project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
};

use super::super::{
    footprint::{FirstLayerBounds, instance_model_bounds},
    motion,
    value::{self, Value},
};

/// `in_head_wrap_detect_zone` (`GCode.cpp:3936-3959`): union every selected
/// instance bounding-box projection with the print-level first-layer hull,
/// then test whether any outline of that union lies inside the head wrap
/// detect zone polygon. Evaluated once per emission state.
pub(in crate::project_slice::gcode_emit) fn head_wrap_detect_zone(
    traversal: &PreparedPostClassicTraversal,
    first_layer_hull: &[Point],
) -> Result<bool, SliceError> {
    let zone_mm = &traversal
        .resolved
        .views
        .full
        .printer
        .remaining
        .head_wrap_detect_zone;
    let scale = traversal.scale;
    let (offset_x, offset_y) = motion::writer_xy_offset(traversal)?;
    let offset_x = scale.checked_scale(offset_x);
    let offset_y = scale.checked_scale(offset_y);
    let zone: Vec<Point> = zone_mm
        .0
        .iter()
        .filter_map(|point| {
            let x = scale.checked_scale(point.x)? + offset_x?;
            let y = scale.checked_scale(point.y)? + offset_y?;
            Some(Point::new(x, y))
        })
        .collect();
    Ok(zone.len() >= 3 && head_wrap_union_hits_zone(traversal, first_layer_hull, &zone))
}

pub(super) fn insert_head_wrap_detect_zone(
    config: &mut value::Config,
    in_head_wrap_detect_zone: bool,
) {
    config.insert(
        "in_head_wrap_detect_zone",
        Value::option_bool(in_head_wrap_detect_zone),
    );
}

fn head_wrap_union_hits_zone(
    traversal: &PreparedPostClassicTraversal,
    first_layer_hull: &[Point],
    zone: &[Point],
) -> bool {
    let scale = traversal.scale;
    let mut projections = Vec::new();
    for index in 0..traversal.objects.len() {
        let (resolved, group) = traversal.print_object_config(index);
        let source = &traversal.project.objects()[resolved.source_object_index];
        for &member in &group.instance_indices {
            let Some(projection) = instance_projection(source, &source.instances()[member], scale)
            else {
                continue;
            };
            projections.push(projection);
        }
    }
    if first_layer_hull.len() >= 3 {
        projections.push(Polygon::new(first_layer_hull.to_vec()));
    }
    if projections.is_empty() {
        return false;
    }
    let Ok(project_polys) = union_polygons_paths(&projections) else {
        return false;
    };
    let zone_polygon = Polygon::new(zone.to_vec());
    matches!(
        intersection_pl(&project_polys, std::slice::from_ref(&zone_polygon)),
        Ok(polylines) if !polylines.is_empty()
    )
}

fn instance_projection(
    source: &crate::ProjectObject,
    instance: &crate::ProjectInstance,
    scale: CoordinateScale,
) -> Option<Polygon> {
    let (min, max) = instance_model_bounds(source, instance)?;
    let min_x = scale.checked_scale(min.x)?;
    let min_y = scale.checked_scale(min.y)?;
    let max_x = scale.checked_scale(max.x)?;
    let max_y = scale.checked_scale(max.y)?;
    Some(Polygon::new(vec![
        Point::new(min_x, min_y),
        Point::new(max_x, min_y),
        Point::new(max_x, max_y),
        Point::new(min_x, max_y),
    ]))
}

/// GCode.cpp:3925-3933 translates the print hull bounds to print space and
/// publishes the default zero box when the hull is empty; :3993-4000 publishes
/// the separate center, already in plate coordinates, with a zero default when
/// no object box is defined.
pub(super) fn insert_first_layer_bounds(
    config: &mut value::Config,
    bounds: Option<FirstLayerBounds>,
    center: Option<[f64; 2]>,
    (origin_x, origin_y): (f64, f64),
) {
    let point = |x, y| Value::List(vec![Value::number(x), Value::number(y)]);
    let [center_x, center_y] = center.unwrap_or([0.0, 0.0]);
    config.insert(
        "first_layer_center_no_wipe_tower",
        point(center_x, center_y),
    );
    let (min_x, min_y, max_x, max_y) = bounds.map_or((0.0, 0.0, 0.0, 0.0), |bounds| {
        (
            bounds.0 - origin_x,
            bounds.1 - origin_y,
            bounds.2 - origin_x,
            bounds.3 - origin_y,
        )
    });
    config.insert("first_layer_print_min", point(min_x, min_y));
    config.insert("first_layer_print_max", point(max_x, max_y));
    config.insert(
        "first_layer_print_size",
        point(max_x - min_x, max_y - min_y),
    );
}

/// `print_bed_min`/`print_bed_max`/`print_bed_size` from the printable-area
/// bounding box (`GCode.cpp:2908-2912`).
pub(super) fn insert_adaptive_bed_mesh(config: &mut value::Config) {
    let Some(mesh_min) = point_value(config, "bed_mesh_min") else {
        return;
    };
    let Some(mesh_max) = point_value(config, "bed_mesh_max") else {
        return;
    };
    let bounds_min = point_value(config, "first_layer_print_min").unwrap_or(mesh_min);
    let bounds_max = point_value(config, "first_layer_print_max").unwrap_or(mesh_max);
    let margin = config
        .get("adaptive_bed_mesh_margin")
        .and_then(Value::as_number)
        .unwrap_or(0.0);
    let minimum = [
        mesh_min[0].max(bounds_min[0] - margin),
        mesh_min[1].max(bounds_min[1] - margin),
    ];
    let maximum = [
        mesh_max[0].min(bounds_max[0] + margin),
        mesh_max[1].min(bounds_max[1] + margin),
    ];
    let distance = point_value(config, "bed_mesh_probe_distance").unwrap_or([50.0, 50.0]);
    let mut probe_count = [
        ((maximum[0] - minimum[0]) / distance[0].max(1.0)).ceil() + 1.0,
        ((maximum[1] - minimum[1]) / distance[1].max(1.0)).ceil() + 1.0,
    ];
    probe_count[0] = probe_count[0].max(3.0);
    probe_count[1] = probe_count[1].max(3.0);
    let algorithm = if probe_count[0] * probe_count[1] <= 6.0 {
        "lagrange"
    } else {
        if config.get("gcode_flavor").map(Value::as_string).as_deref() == Some("klipper") {
            probe_count[0] = probe_count[0].max(4.0);
            probe_count[1] = probe_count[1].max(4.0);
        }
        "bicubic"
    };
    let point = |coordinates: [f64; 2]| {
        Value::List(
            coordinates
                .into_iter()
                .map(Value::number)
                .collect::<Vec<_>>(),
        )
    };
    config.insert("adaptive_bed_mesh_min", point(minimum));
    config.insert("adaptive_bed_mesh_max", point(maximum));
    config.insert("bed_mesh_probe_count", point(probe_count));
    config.insert("bed_mesh_algo", Value::String(algorithm.to_owned()));
}

fn point_value(config: &value::Config, key: &str) -> Option<[f64; 2]> {
    let value = config.get(key)?;
    if let Value::String(text) = value {
        let separator = if text.contains(',') { ',' } else { 'x' };
        let mut parts = text.split(separator);
        let x = parts.next()?.trim().parse().ok()?;
        let y = parts.next()?.trim().parse().ok()?;
        if parts.next().is_none() {
            return Some([x, y]);
        }
    }
    if let Value::Point { x, y } = value {
        return Some([*x, *y]);
    }
    Some([value.index(0)?.as_number()?, value.index(1)?.as_number()?])
}

pub(super) fn insert_print_bed_bounds(config: &mut value::Config) {
    let Some(area) = config.get("printable_area") else {
        return;
    };
    let corners = area
        .iter_list()
        .filter_map(|corner| {
            let text = corner.as_string();
            let (x, y) = text.split_once('x')?;
            Some((x.parse::<f64>().ok()?, y.parse::<f64>().ok()?))
        })
        .collect::<Vec<_>>();
    if corners.is_empty() {
        return;
    }
    let min_x = corners
        .iter()
        .map(|(x, _)| *x)
        .fold(f64::INFINITY, f64::min);
    let min_y = corners
        .iter()
        .map(|(_, y)| *y)
        .fold(f64::INFINITY, f64::min);
    let max_x = corners
        .iter()
        .map(|(x, _)| *x)
        .fold(f64::NEG_INFINITY, f64::max);
    let max_y = corners
        .iter()
        .map(|(_, y)| *y)
        .fold(f64::NEG_INFINITY, f64::max);
    let point = |x: f64, y: f64| Value::List(vec![Value::number(x), Value::number(y)]);
    config.insert("print_bed_min", point(min_x, min_y));
    config.insert("print_bed_max", point(max_x, max_y));
    config.insert("print_bed_size", point(max_x - min_x, max_y - min_y));
}
