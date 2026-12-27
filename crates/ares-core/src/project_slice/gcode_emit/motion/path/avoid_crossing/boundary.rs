//! Avoid-crossing boundary construction — a source-cited port of
//! `GCode/AvoidCrossingPerimeters.cpp` (`inner_offset` :1014-1098,
//! `resample_polygon` :825-840, `init_boundary` :1197-1229,
//! `get_boundary` :1099-1134).

mod resample;

use crate::geometry::{
    ClipperError, Coord, CoordinateScale, EdgeGrid, ExPolygon, JoinType, Point, Polygon,
    difference_ex, offset_expolygons, offset_paths, union_expolygons,
};
use crate::project_slice::gcode_emit::motion::state::AvoidCrossingGeometry;
use resample::inner_offset;

pub(super) const MITER_LIMIT: f64 = 2.0;

/// The routing boundary: the inner-offset slice union as contours, an edge
/// grid over them, and per-contour cumulative distances (`boundaries_params`,
/// accumulated in `f32` per `AvoidCrossingPerimeters.cpp:870-876`).
#[derive(Clone)]
pub(super) struct Boundary {
    pub(super) contours: Vec<Vec<Point>>,
    pub(super) grid: EdgeGrid,
    pub(super) contour_lengths: Vec<Vec<f32>>,
    bounds: (Point, Point),
}

#[cfg_attr(
    not(target_arch = "wasm32"),
    expect(clippy::large_enum_variant, reason = "avoid a transient allocation")
)]
pub(super) enum BuildResult {
    Unavailable,
    Empty,
    Ready(Boundary),
}

impl Boundary {
    /// `get_boundary_external` + the merge-points `init_boundary`
    /// overload (`AvoidCrossingPerimeters.cpp:1137-1189, 1216-1229`): every
    /// hole of every print object at this print z, made CCW and expanded by
    /// half the cross-object average perimeter spacing (miter join), then
    /// reversed so normals point outward; the merged bbox is padded by its
    /// radius so endpoint-leaving travels stay inside the grid.
    pub(in crate::project_slice::gcode_emit) fn build_external(
        chunk_slices: &[ExPolygon],
        perimeter_spacing_mm: f64,
        scale: CoordinateScale,
        endpoints: [Point; 2],
    ) -> Result<BuildResult, ClipperError> {
        let unit = |millimetres: f64| scale.checked_scale(millimetres);
        let Some(scaled_spacing) = unit(perimeter_spacing_mm) else {
            return Ok(BuildResult::Unavailable);
        };
        let scaled_spacing = scaled_spacing as f32;
        // CW holes reversed to CCW before the positive offset
        // (`polygons_reverse(holes_per_obj)`). Keep the plate/world frame
        // (`AvoidCrossingPerimeters.cpp:1189-1210`) so routing matches
        // upstream's truncation-toward-zero sign semantics.
        let holes = chunk_slices
            .iter()
            .flat_map(|expolygon| expolygon.holes())
            .map(|hole| {
                let mut points = hole.points().to_vec();
                points.reverse();
                Polygon::new(points)
            })
            .collect::<Vec<_>>();
        if holes.is_empty() {
            return Ok(BuildResult::Empty);
        }
        let expanded = offset_paths(&holes, 0.5 * scaled_spacing, JoinType::Miter, 3.0)?;
        if expanded.is_empty() {
            return Ok(BuildResult::Empty);
        }
        // Reverse every contour so the router's inward vertex offsets
        // steer travels around the hole instead of into it.
        let contours = expanded
            .iter()
            .map(|polygon| {
                let mut points = polygon.points().to_vec();
                points.reverse();
                points
            })
            .collect::<Vec<_>>();
        let (mut min, mut max) = contours_bounds(&contours);
        for point in endpoints {
            min = Point::new(min.x().min(point.x()), min.y().min(point.y()));
            max = Point::new(max.x().max(point.x()), max.y().max(point.y()));
        }
        // `init_boundary(boundary, polygons, merge_points)` pads by the
        // bbox radius so travel endpoints outside the contours stay in the
        // grid (`AvoidCrossingPerimeters.cpp:1216-1229`); `SCALED_EPSILON`
        // padding lost later travels whose start left the grid.
        // `radius() = 0.5 * (max - min).cast<double>().norm()` and
        // `Point(double, double)` rounds each coordinate
        // (`BoundingBox.cpp:189-209`, `Point.hpp:196`), so the pad is
        // `round(0.5 * sqrt(dx*dx + dy*dy))`; `f64::round` rounds half
        // away from zero exactly like `std::round`.
        let dx = (max.x() - min.x()) as f64;
        let dy = (max.y() - min.y()) as f64;
        let radius = (0.5 * (dx * dx + dy * dy).sqrt()).round() as Coord;
        let padded_min = Point::new(
            min.x().saturating_sub(radius),
            min.y().saturating_sub(radius),
        );
        let padded_max = Point::new(
            max.x().saturating_add(radius),
            max.y().saturating_add(radius),
        );
        let grid_resolution = unit(1.0).unwrap_or(1_000_000);
        let grid = EdgeGrid::new_from_contours(
            contours.iter().map(|contour| contour.as_slice()),
            padded_min,
            padded_max,
            grid_resolution,
        )?;
        let contour_lengths = contours
            .iter()
            .map(|contour| cumulative_distances(contour))
            .collect();
        Ok(BuildResult::Ready(Boundary {
            contours,
            grid,
            contour_lengths,
            bounds: (padded_min, padded_max),
        }))
    }

    pub(super) fn contour(&self, index: usize) -> &[Point] {
        &self.contours[index]
    }

    pub(super) fn lengths(&self, index: usize) -> &[f32] {
        &self.contour_lengths[index]
    }

    pub(super) fn contains(&self, point: Point) -> bool {
        let (min, max) = self.bounds;
        point.x() >= min.x() && point.y() >= min.y() && point.x() <= max.x() && point.y() <= max.y()
    }

    /// `get_boundary` + `init_boundary`: `union_ex(inner_offset(lslices,
    /// 1.5 * perimeter_spacing))`, minus an inset of the top fill surfaces,
    /// gridded at 1 mm cells.
    pub(in crate::project_slice::gcode_emit) fn build(
        geometry: &AvoidCrossingGeometry<'_>,
        scale: CoordinateScale,
        endpoints: [Point; 2],
    ) -> Result<BuildResult, ClipperError> {
        if geometry.layer_slices.is_empty() || geometry.perimeter_spacing <= 0.0 {
            return Ok(BuildResult::Unavailable);
        }
        let unit = |millimetres: f64| scale.checked_scale(millimetres);
        // `Flow::scaled_spacing` truncates before `get_perimeter_spacing`
        // converts to float; retain scaled units for all boundary radii.
        let Some(scaled_spacing) = unit(f64::from(geometry.perimeter_spacing)) else {
            return Ok(BuildResult::Unavailable);
        };
        Self::build_with_spacing(geometry, scale, endpoints, scaled_spacing as f32, None)
    }

    pub(super) fn build_with_spacing(
        geometry: &AvoidCrossingGeometry<'_>,
        scale: CoordinateScale,
        endpoints: [Point; 2],
        scaled_spacing: f32,
        normal_support_below: Option<&[ExPolygon]>,
    ) -> Result<BuildResult, ClipperError> {
        if geometry.layer_slices.is_empty()
            && normal_support_below.is_none_or(<[ExPolygon]>::is_empty)
        {
            return Ok(BuildResult::Unavailable);
        }
        let unit = |millimetres: f64| scale.checked_scale(millimetres);
        let offset_dis = 1.5 * f64::from(scaled_spacing);
        let active = inner_offset(geometry.layer_slices, offset_dis, scale)?;
        let mut boundary = union_expolygons(&active, &[])?;
        if let Some(below) = normal_support_below {
            // AvoidCrossingPerimeters.cpp:1122–1136 insets each layer before their union.
            let below = inner_offset(below, offset_dis, scale)?;
            boundary = union_expolygons(&boundary, &below)?;
        }
        if !geometry.top_surfaces.is_empty() {
            // perimeter_offset = spacing / 2; the diff insets the top
            // surfaces by 1.2 * perimeter_offset. `offset_ex` defaults:
            // jtMiter / DefaultMiterLimit 3.0 (ClipperUtils.hpp:19,27).
            let inset_by = 0.6 * f64::from(scaled_spacing);
            // AvoidCrossingPerimeters.cpp:1141-1152 unites all top surfaces
            // before the inward miter offset, so touching region surfaces close
            // the gap between them.
            let top = union_expolygons(
                &geometry
                    .top_surfaces
                    .iter()
                    .map(|expolygon| (*expolygon).clone())
                    .collect::<Vec<_>>(),
                &[],
            )?;
            let inset = offset_expolygons(&top, -(inset_by as f32), JoinType::Miter, 3.0)?;
            boundary = difference_ex(&boundary, &inset)?;
        }
        if boundary.is_empty() {
            return Ok(BuildResult::Empty);
        }
        let contours = boundary
            .iter()
            .flat_map(|expolygon| {
                std::iter::once(expolygon.contour())
                    .chain(expolygon.holes())
                    .map(|polygon| polygon.points().to_vec())
            })
            .collect::<Vec<_>>();
        let (mut min, mut max) = contours_bounds(&contours);
        for point in endpoints {
            min = Point::new(min.x().min(point.x()), min.y().min(point.y()));
            max = Point::new(max.x().max(point.x()), max.y().max(point.y()));
        }
        // `init_boundary(boundary, polygons, merge_points)` pads the bounds by
        // the bbox radius so travel endpoints outside the contours stay in
        // the grid (`AvoidCrossingPerimeters.cpp:1216-1229`).
        // `radius() = 0.5 * (max - min).cast<double>().norm()` and
        // `Point(double, double)` rounds each coordinate
        // (`BoundingBox.cpp:189-209`, `Point.hpp:196`), so the pad is
        // `round(0.5 * sqrt(dx*dx + dy*dy))`; `f64::round` rounds half
        // away from zero exactly like `std::round`.
        let dx = (max.x() - min.x()) as f64;
        let dy = (max.y() - min.y()) as f64;
        let radius = (0.5 * (dx * dx + dy * dy).sqrt()).round() as Coord;
        let padded_min = Point::new(
            min.x().saturating_sub(radius),
            min.y().saturating_sub(radius),
        );
        let padded_max = Point::new(
            max.x().saturating_add(radius),
            max.y().saturating_add(radius),
        );
        let grid_resolution = unit(1.0).unwrap_or(1_000_000);
        let grid = EdgeGrid::new_from_contours(
            contours.iter().map(|contour| contour.as_slice()),
            padded_min,
            padded_max,
            grid_resolution,
        )?;
        let contour_lengths = contours
            .iter()
            .map(|contour| cumulative_distances(contour))
            .collect();
        Ok(BuildResult::Ready(Boundary {
            contours,
            grid,
            contour_lengths,
            bounds: (padded_min, padded_max),
        }))
    }
}

fn cumulative_distances(contour: &[Point]) -> Vec<f32> {
    let mut lengths = Vec::with_capacity(contour.len() + 1);
    lengths.push(0.0_f32);
    let mut total = 0.0_f32;
    for pair in contour.windows(2) {
        total += edge_norm_as_f32(pair[0], pair[1]);
        lengths.push(total);
    }
    if let Some(&last) = contour.last() {
        total += edge_norm_as_f32(last, contour[0]);
        lengths.push(total);
    }
    lengths
}

/// `float((b - a).cast<double>().norm())` (`AvoidCrossingPerimeters.cpp:874-875`).
fn edge_norm_as_f32(first: Point, second: Point) -> f32 {
    let dx = (second.x() - first.x()) as f64;
    let dy = (second.y() - first.y()) as f64;
    (dx * dx + dy * dy).sqrt() as f32
}

pub(super) fn contours_bounds(contours: &[Vec<Point>]) -> (Point, Point) {
    let first = contours
        .iter()
        .flatten()
        .copied()
        .next()
        .expect("nonempty contours");
    let mut min = first;
    let mut max = first;
    for &point in contours.iter().flatten() {
        min = Point::new(min.x().min(point.x()), min.y().min(point.y()));
        max = Point::new(max.x().max(point.x()), max.y().max(point.y()));
    }
    (min, max)
}
