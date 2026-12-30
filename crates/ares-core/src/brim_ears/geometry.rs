//! Geometry of `GLGizmoBrimEars` at v2.5.0 (`GLGizmoBrimEars.cpp:961-1089,1177-1238`).

use crate::BrimPoint;
use crate::brims::ears::candidates;
use crate::geometry::ClipperError;
use crate::geometry::{CoordinateScale, ExPolygon, FillRule, JoinType, Point, Polygon, Polyline};
use crate::geometry::{
    append_simplified_expolygon, difference_ex, intersection_open_polylines_ex, offset2_ex,
    point_in_polygon, simplification, union_ex, union_expolygons,
};
use crate::mesh_slicer::{
    chain_lines_by_triangle_connectivity, coplanar_edges, index_mesh_edges, make_loops,
    slice_mesh_on_planes,
};
use crate::{CancelToken, ProjectVolumeType, SliceError, Transform3d};

pub(crate) const SCALING_FACTOR: f64 = 0.000_001;
const POLY_SIDE_COUNT: usize = 24;

pub(crate) struct VolumeSlice<'a> {
    pub volume_type: ProjectVolumeType,
    pub vertices: &'a [[f32; 3]],
    pub indices: &'a [[u32; 3]],
    pub instance: Transform3d,
    pub volume: Transform3d,
}

fn geometry_error(_: ClipperError) -> SliceError {
    SliceError::InvalidInput("brim ears geometry failed".into())
}

pub(crate) fn generate_points(
    polygon: &mut Polygon,
    detection_radius: f32,
    max_angle: f32,
    is_outer: bool,
) -> Vec<Point> {
    let angle_threshold = (180.0 - f64::from(max_angle)) * std::f64::consts::PI / 180.0;
    let mut points = Vec::new();
    if detection_radius > 0.0 && !polygon.points().is_empty() {
        let tolerance = f64::from(detection_radius) / SCALING_FACTOR;
        let mut closed = polygon.points().to_vec();
        closed.push(polygon.points()[0]);
        let mut simplified = simplification::douglas_peucker(&closed, tolerance);
        if simplified.len() > 4 {
            simplified.pop();
        }
        *polygon = Polygon::new(simplified);
    }
    if !polygon.points().is_empty() {
        points.extend(candidates(polygon.points(), angle_threshold, is_outer));
    }
    points
}

fn union_loops(loops: &[Polygon]) -> Result<Vec<ExPolygon>, SliceError> {
    union_ex(loops, FillRule::NonZero).map_err(geometry_error)
}

fn closing_offset(union: &[ExPolygon]) -> Result<(Vec<ExPolygon>, Vec<ExPolygon>), SliceError> {
    let scale = CoordinateScale::Normal;
    let closing_radius = 0.1_f32;
    let extra_offset = 0.05_f32;
    let offset_out = (scale.scaled_delta(f64::from(closing_radius))) as f32;
    let offset_in = -(scale.scaled_delta(f64::from(closing_radius - extra_offset))) as f32;
    let offsetted =
        offset2_ex(union, offset_out, offset_in, JoinType::Miter, 3.0).map_err(geometry_error)?;
    let resolution = (0.01_f64 / SCALING_FACTOR) as f32 as f64;
    let mut simplified = Vec::new();
    for expolygon in &offsetted {
        append_simplified_expolygon(expolygon.clone(), resolution, &mut simplified)
            .map_err(geometry_error)?;
    }
    Ok((offsetted, simplified))
}

fn make_expolygons(loops: &[Polygon]) -> Result<Vec<ExPolygon>, SliceError> {
    let union = union_loops(loops)?;
    Ok(closing_offset(&union)?.1)
}

fn slice_volume_loops(
    volume: &VolumeSlice<'_>,
    scale: CoordinateScale,
) -> Result<Option<Vec<Polygon>>, SliceError> {
    if !matches!(
        volume.volume_type,
        ProjectVolumeType::ModelPart | ProjectVolumeType::NegativeVolume
    ) || volume.indices.is_empty()
    {
        return Ok(None);
    }
    let transform = volume.instance.then(volume.volume);
    let triangles = if transform.rotation_determinant() < 0.0 {
        volume
            .indices
            .iter()
            .map(|&[a, b, c]| [a, c, b])
            .collect::<Vec<_>>()
    } else {
        volume.indices.to_vec()
    };
    let topology = index_mesh_edges(&triangles)?;
    // TriangleMeshSlicer.cpp:2090-2102: an exact identity transform scales each coordinate
    // with single-precision `scaled<float>(p)` (`p / float(SCALING_FACTOR)`), while the
    // non-identity path prescales the transform in double precision.
    let slicing_transform = transform.prescaled_xy(scale.factor());
    let factor_f32 = scale.factor() as f32;
    let vertices = volume
        .vertices
        .iter()
        .map(|vertex| {
            let transformed = if transform == Transform3d::IDENTITY {
                [vertex[0] / factor_f32, vertex[1] / factor_f32, vertex[2]]
            } else {
                let point = crate::Point3d::new(
                    f64::from(vertex[0]),
                    f64::from(vertex[1]),
                    f64::from(vertex[2]),
                );
                slicing_transform.transform_point_f32(point)
            };
            if transformed.iter().all(|value| value.is_finite()) {
                Ok(transformed)
            } else {
                Err(SliceError::InvalidInput(
                    "brim ears mesh coordinate is nonfinite".into(),
                ))
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    let plane_vertices = volume
        .vertices
        .iter()
        .map(|vertex| {
            let point = crate::Point3d::new(
                f64::from(vertex[0]),
                f64::from(vertex[1]),
                f64::from(vertex[2]),
            );
            let transformed = transform.transform_point(point);
            [transformed.x, transformed.y, transformed.z]
        })
        .collect::<Vec<_>>();
    let coplanar = coplanar_edges(&plane_vertices, &triangles, &topology, scale.factor());
    let canceled = CancelToken::new();
    let layers = slice_mesh_on_planes(&vertices, &triangles, &[0.1_f32], &topology, &canceled)?;
    let Some(lines) = layers.into_iter().next() else {
        return Ok(None);
    };
    let max_gap = scale
        .checked_scale(2.0)
        .ok_or_else(|| SliceError::InvalidInput("brim ears loop gap overflow".into()))?;
    let loops = make_loops(
        chain_lines_by_triangle_connectivity(lines, &coplanar),
        max_gap,
    );
    Ok(Some(loops.polygons().to_vec()))
}

pub(crate) fn first_layer(volumes: &[VolumeSlice<'_>]) -> Result<Vec<ExPolygon>, SliceError> {
    let scale = CoordinateScale::Normal;
    let mut parts = Vec::new();
    let mut negatives = Vec::new();
    for volume in volumes {
        let Some(loops) = slice_volume_loops(volume, scale)? else {
            continue;
        };
        let layer = make_expolygons(&loops)?;
        let target = if volume.volume_type == ProjectVolumeType::ModelPart {
            &mut parts
        } else {
            &mut negatives
        };
        *target = union_expolygons(target, &layer).map_err(geometry_error)?;
    }
    difference_ex(&parts, &negatives).map_err(geometry_error)
}

fn dp_count(points: &[Point], tolerance: f64) -> usize {
    simplification::douglas_peucker(points, tolerance).len()
}

pub(crate) fn detection_radius_max(first_layer: &[ExPolygon]) -> f64 {
    let mut max_dist = 0.0_f64;
    for expolygon in first_layer {
        let contour = expolygon.contour().points();
        if contour.is_empty() {
            continue;
        }
        let mut points = contour.to_vec();
        points.push(points[0]);
        let mut tolerance = 0.0_f64;
        let mut min_points = dp_count(&points, 0.0);
        let mut repeat = 0;
        let mut loop_protect = 0;
        loop {
            loop_protect += 1;
            tolerance += 10.0;
            let num = dp_count(&points, tolerance / SCALING_FACTOR);
            if num == min_points {
                repeat += 1;
            }
            let done = num == min_points && repeat > 1;
            min_points = num;
            if done || loop_protect > 100 {
                break;
            }
        }
        loop_protect = 0;
        loop {
            loop_protect += 1;
            tolerance -= 1.0;
            let num = dp_count(&points, tolerance / SCALING_FACTOR);
            if num <= min_points {
                min_points = num;
            } else {
                break;
            }
            if loop_protect > 100 {
                break;
            }
        }
        tolerance += 1.0;
        if tolerance > max_dist {
            max_dist = tolerance;
        }
    }
    if max_dist > 100.0 || max_dist <= 0.0 {
        100.0
    } else {
        max_dist
    }
}

fn point_transform(point: BrimPoint, transform: Transform3d) -> [f32; 3] {
    let result = transform.transform_point(crate::Point3d::new(
        f64::from(point.position[0]),
        f64::from(point.position[1]),
        f64::from(point.position[2]),
    ));
    [result.x as f32, result.y as f32, result.z as f32]
}

pub(crate) fn make_polygon(point: BrimPoint, transform: Transform3d) -> ExPolygon {
    let pos = point_transform(point, transform);
    let size_ear = (f64::from(point.head_front_radius) / SCALING_FACTOR) as i64;
    let contour = (0..POLY_SIDE_COUNT)
        .map(|index| {
            let angle = 2.0 * std::f64::consts::PI * index as f64 / POLY_SIDE_COUNT as f64;
            Point::new(
                (size_ear as f64 * angle.cos()).round() as i64,
                (size_ear as f64 * angle.sin()).round() as i64,
            )
        })
        .collect::<Vec<_>>();
    let pt_x = (f64::from(pos[0]) / SCALING_FACTOR) as i32;
    let pt_y = (f64::from(pos[1]) / SCALING_FACTOR) as i32;
    ExPolygon::new(
        Polygon::new(
            contour
                .into_iter()
                .map(|point| Point::new(point.x() + i64::from(pt_x), point.y() + i64::from(pt_y)))
                .collect(),
        ),
        Vec::new(),
    )
}

fn polygon_to_polyline(polygon: &Polygon) -> Option<Polyline> {
    let points = polygon.points();
    let first = *points.first()?;
    let mut closed = points.to_vec();
    closed.push(first);
    Some(Polyline::new(closed))
}

fn expolygon_to_polylines(expolygon: &ExPolygon) -> Vec<Polyline> {
    let mut polylines = Vec::new();
    if let Some(contour) = polygon_to_polyline(expolygon.contour()) {
        polylines.push(contour);
    }
    for hole in expolygon.holes() {
        if let Some(polyline) = polygon_to_polyline(hole) {
            polylines.push(polyline);
        }
    }
    polylines
}

fn polygon_contains(polygon: &Polygon, point: Point, border_result: bool) -> bool {
    let inside = point_in_polygon(point, polygon.points());
    if inside == -1 {
        border_result
    } else {
        inside % 2 == 1
    }
}

fn expolygon_contains(expolygon: &ExPolygon, point: Point) -> bool {
    if !polygon_contains(expolygon.contour(), point, true) {
        return false;
    }
    !expolygon
        .holes()
        .iter()
        .any(|hole| polygon_contains(hole, point, false))
}

fn expolygon_overlaps(left: &ExPolygon, right: &ExPolygon) -> Result<bool, SliceError> {
    if left.contour().points().is_empty() || right.contour().points().is_empty() {
        return Ok(false);
    }
    let subject = expolygon_to_polylines(right);
    let clipped = intersection_open_polylines_ex(&subject, std::slice::from_ref(left))
        .map_err(geometry_error)?;
    if !clipped.is_empty() {
        return Ok(true);
    }
    Ok(left
        .contour()
        .points()
        .first()
        .is_some_and(|&point| expolygon_contains(right, point)))
}

fn overlaps(expolygons: &[ExPolygon], polygon: &ExPolygon) -> Result<bool, SliceError> {
    for expolygon in expolygons {
        if expolygon_overlaps(expolygon, polygon)? {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) fn find_single(
    points: &[BrimPoint],
    first_layer: &[ExPolygon],
    transform: Transform3d,
) -> Result<Vec<bool>, SliceError> {
    if points.is_empty() {
        return Ok(Vec::new());
    }
    let mut model = first_layer.to_vec();
    let mut remaining: std::collections::BTreeMap<usize, BrimPoint> =
        points.iter().copied().enumerate().collect();
    let mut iterations = 0_u64;
    while !remaining.is_empty() {
        iterations += 1;
        if iterations > 99_999_999 {
            break;
        }
        let mut accepted = None;
        for (&index, &point) in &remaining {
            let ear = make_polygon(point, transform);
            if overlaps(&model, &ear)? {
                model.push(ear);
                model = union_expolygons(&model, &[]).map_err(geometry_error)?;
                accepted = Some(index);
                break;
            }
        }
        match accepted {
            Some(index) => {
                remaining.remove(&index);
            }
            None => break,
        }
    }
    Ok(points
        .iter()
        .enumerate()
        .map(|(index, _)| remaining.contains_key(&index))
        .collect())
}
