//! Straight scanline families shared by Grid, Triangles, Stars, and Cubic.
//! Rewrites `FillRectilinear::fill_surface_by_multilines`
//! (`FillRectilinear.cpp:2996-3046`).

use super::{
    checked_rotate::{rotate_points, rotate_points_with_trig},
    connect::{FillBoundary, FillConnectionParams, connect_infill_polygons},
};
use crate::geometry::{
    BoundingBox, ClipperError, CoordinateScale, ExPolygon, JoinType, Line, Point, Polygon,
    Polyline, intersection_open_polylines, offset_expolygon,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MultilineFillParams {
    pub(crate) spacing: f64,
    pub(crate) overlap: f64,
    pub(crate) angle: f32,
    /// Anchor for the infill grid — the PRINT OBJECT bounding box center
    /// (`Fill::bounding_box`, FillBase.cpp:297-301), rotated into each
    /// family frame like upstream `refpt`.
    pub(crate) reference: Point,
    pub(crate) density: f32,
    pub(crate) multiline: i32,
    pub(crate) anchor_length: f32,
    pub(crate) anchor_length_max: f32,
    pub(crate) dont_sort: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sweep {
    pub(crate) angle: f32,
    pub(crate) shift: f32,
}

pub(crate) fn fill_surface(
    surface: &ExPolygon,
    params: MultilineFillParams,
    sweeps: &[Sweep],
    scale: CoordinateScale,
) -> Result<Vec<Polyline>, ClipperError> {
    fill_surface_with_overlap_removal(surface, params, sweeps, scale, false)
}

/// Lateral-only entry point for `FillRectilinear::fill_surface_by_multilines`.
/// The upstream gate at `FillRectilinear.cpp:3031-3032` runs after intersection
/// and before connection for lateral patterns with multiline > 1.
pub(crate) fn fill_surface_lateral(
    surface: &ExPolygon,
    params: MultilineFillParams,
    sweeps: &[Sweep],
    scale: CoordinateScale,
) -> Result<Vec<Polyline>, ClipperError> {
    fill_surface_with_overlap_removal(surface, params, sweeps, scale, true)
}

fn fill_surface_with_overlap_removal(
    surface: &ExPolygon,
    params: MultilineFillParams,
    sweeps: &[Sweep],
    scale: CoordinateScale,
    lateral: bool,
) -> Result<Vec<Polyline>, ClipperError> {
    debug_assert!(!sweeps.is_empty());
    let reference = params.reference;
    // Upstream `ExPolygonWithOffset(surface, 0, float(scale_(...)))`: the
    // explicit float cast narrows the scaled expansion before the ctor's
    // coord_t parameter truncates it (the contraction passes float directly).
    let expansion_scaled = (((params.overlap + 0.5 * f64::from(params.multiline) * params.spacing)
        / scale.factor()) as f32) as i64;
    let expanded = offset_expolygon(surface, expansion_scaled as f32, JoinType::Miter, 3.0)?;
    if expanded.is_empty() {
        return Ok(Vec::new());
    }
    let contraction = (-0.5 * params.spacing / scale.factor()) as f32;
    let mut contracted = offset_expolygon(surface, contraction, JoinType::Miter, 3.0)?;
    if contracted.is_empty() {
        contracted.push(surface.clone());
    }
    let mut boundaries = Vec::new();
    for component in contracted {
        let (mut contour, holes) = component.into_parts();
        // Upstream's `offset_ex` (ClipperLib) always returns outer contours
        // CCW and holes CW; the open-path intersection output direction
        // depends on that convention, so normalize ours the same way.
        if contour.area() < 0.0 {
            contour.reverse();
        }
        boundaries.push(contour);
        for mut hole in holes {
            if hole.area() >= 0.0 {
                hole.reverse();
            }
            boundaries.push(hole);
        }
    }

    let family_density = params.density / sweeps.len() as f32;
    let line_width = scale
        .checked_scale(params.spacing)
        .ok_or(ClipperError::CoordinateOutOfRange)?;
    let epsilon = scale
        .checked_scale(1.0e-4)
        .ok_or(ClipperError::CoordinateOutOfRange)?;
    let x_margin = line_width
        .checked_add(epsilon)
        .ok_or(ClipperError::CoordinateOutOfRange)?;
    let mut lines = Vec::new();
    for sweep in sweeps {
        for component in &expanded {
            lines.extend(generate_family(FamilyRequest {
                component,
                source: surface,
                reference,
                params,
                density: family_density,
                sweep: *sweep,
                x_margin,
                scale,
            })?);
        }
    }
    if lines.is_empty() {
        return Ok(Vec::new());
    }
    // Upstream `fill_surface_by_multilines` (FillRectilinear.cpp:3023-3033):
    // apply the multiline offset after all sweeps, then clip once against the
    // contracted surface.
    lines = super::multiline_offset::apply(lines, params.multiline, params.spacing, scale)?;
    let mut lines = intersection_open_polylines(&lines, &boundaries)?;
    if lateral && params.multiline > 1 {
        let line_width = scale
            .checked_scale(params.spacing)
            .ok_or(ClipperError::CoordinateOutOfRange)?;
        remove_overlapped(&mut lines, line_width);
    }
    let lines = super::join_close_ends::join_cut_outlines(lines, params.multiline, scale);
    let bbox = BoundingBox::from_expolygon(surface)
        .expect("the multiline fill surface contour must be nonempty");
    connect_infill_polygons(
        lines,
        FillBoundary {
            polygons: &boundaries,
            bbox,
        },
        params.spacing,
        FillConnectionParams {
            anchor_length: params.anchor_length,
            anchor_length_max: params.anchor_length_max,
            multiline: params.multiline,
            dont_sort: params.dont_sort,
        },
        scale,
    )
}

/// Port of `FillRectilinear.cpp:2960-2994`: retain the first line whose
/// integer midpoint is not within `0.75 * line_width` of a retained midpoint.
fn remove_overlapped(lines: &mut Vec<Polyline>, line_width: i64) {
    let tolerance = (0.75 * line_width as f64) as i64;
    let mut retained = Vec::with_capacity(lines.len());
    for line in lines.drain(..) {
        let midpoint_point = midpoint(&line);
        let overlapped = retained.iter().any(|existing: &Polyline| {
            let other = midpoint(existing);
            let dx = (midpoint_point.x() - other.x()).abs();
            let dy = (midpoint_point.y() - other.y()).abs();
            !(dy > tolerance && dx > tolerance)
                && Line::new(midpoint_point, other).length() < tolerance as f64
        });
        if !overlapped {
            retained.push(line);
        }
    }
    *lines = retained;
}

fn midpoint(line: &Polyline) -> Point {
    let first = line.points()[0];
    let last = *line.points().last().unwrap();
    Point::new((first.x() + last.x()) / 2, (first.y() + last.y()) / 2)
}

struct FamilyRequest<'a> {
    component: &'a ExPolygon,
    source: &'a ExPolygon,
    reference: Point,
    params: MultilineFillParams,
    density: f32,
    sweep: Sweep,
    x_margin: i64,
    scale: CoordinateScale,
}

fn generate_family(request: FamilyRequest<'_>) -> Result<Vec<Polyline>, ClipperError> {
    let FamilyRequest {
        component,
        source,
        reference,
        params,
        density,
        sweep,
        x_margin,
        scale,
    } = request;
    let angle = params.angle + sweep.angle;
    let rotated_reference = rotate_points(vec![reference], -f64::from(angle))?[0];
    let rotated_source = rotate_expolygon(source, -f64::from(angle))?;
    let (minimum, maximum) = bounds(&rotated_source);
    let rotated = rotate_expolygon(component, -f64::from(angle))?;
    let spacing = ((params.spacing / scale.factor()) * f64::from(params.multiline)
        / f64::from(density)) as i64;
    let shift = scale
        .checked_scale(f64::from(sweep.shift))
        .ok_or(ClipperError::CoordinateOutOfRange)?
        % spacing;
    let reference_x = rotated_reference
        .x()
        .checked_sub(if shift >= 0 { shift } else { spacing + shift })
        .ok_or(ClipperError::CoordinateOutOfRange)?;
    let first_x = align_to_grid(minimum.x(), spacing, reference_x)?;
    let count = usize::try_from(
        (i128::from(maximum.x()) - i128::from(first_x)).div_euclid(i128::from(spacing)) + 1,
    )
    .map_err(|_| ClipperError::CoordinateOutOfRange)?;
    let x_min = minimum
        .x()
        .checked_add(x_margin)
        .ok_or(ClipperError::CoordinateOutOfRange)?;
    let x_max = maximum
        .x()
        .checked_sub(x_margin)
        .ok_or(ClipperError::CoordinateOutOfRange)?;
    let (contour, holes) = rotated.into_parts();
    let mut clip = Vec::with_capacity(holes.len() + 1);
    clip.push(contour);
    clip.extend(holes);
    // The scanline slicer requires upstream's orientation convention (outer
    // CCW, holes CW) for the OUTER_LOW/OUTER_HIGH pairing; normalize the
    // offset output which may arrive flipped.
    for (index, polygon) in clip.iter_mut().enumerate() {
        let needs_ccw = index == 0;
        if (polygon.area() >= 0.0) != needs_ccw {
            polygon.reverse();
        }
    }
    // Exact-rational scanline slicer (`slice_region_by_vertical_lines`,
    // FillRectilinear.cpp:2936-2955): per vertical line, emit the paired
    // (x, low) -> (x, high) spans and rotate the points back immediately
    // (upstream `make_fill_lines` `.rotated(cos_a, sin_a)`).
    let mut lines = vline::vertical_spans(&clip, first_x, spacing, count)
        .into_iter()
        .filter(|span| {
            let x = span.points().first().expect("vline span has a start").x();
            x >= x_min && x <= x_max
        })
        .collect::<Vec<_>>();
    rotate_polylines(&mut lines, f64::from(angle))?;
    Ok(lines)
}

fn bounds(expolygon: &ExPolygon) -> (Point, Point) {
    expolygon
        .contour()
        .points()
        .iter()
        .chain(expolygon.holes().iter().flat_map(|hole| hole.points()))
        .fold(
            (
                Point::new(i64::MAX, i64::MAX),
                Point::new(i64::MIN, i64::MIN),
            ),
            |(minimum, maximum), point| {
                (
                    Point::new(minimum.x().min(point.x()), minimum.y().min(point.y())),
                    Point::new(maximum.x().max(point.x()), maximum.y().max(point.y())),
                )
            },
        )
}

fn align_to_grid(coordinate: i64, spacing: i64, shift: i64) -> Result<i64, ClipperError> {
    i64::try_from(
        i128::from(shift)
            + (i128::from(coordinate) - i128::from(shift)).div_euclid(i128::from(spacing))
                * i128::from(spacing),
    )
    .map_err(|_| ClipperError::CoordinateOutOfRange)
}

fn rotate_expolygon(expolygon: &ExPolygon, angle: f64) -> Result<ExPolygon, ClipperError> {
    let rotate =
        |polygon: &Polygon| rotate_points(polygon.points().to_vec(), angle).map(Polygon::new);
    Ok(ExPolygon::new(
        rotate(expolygon.contour())?,
        expolygon
            .holes()
            .iter()
            .map(rotate)
            .collect::<Result<_, _>>()?,
    ))
}

fn rotate_polylines(polylines: &mut [Polyline], angle: f64) -> Result<(), ClipperError> {
    let (cosine, sine) = (angle.cos(), angle.sin());
    for polyline in polylines {
        let points = std::mem::replace(polyline, Polyline::new(Vec::new())).into_points();
        *polyline = Polyline::new(rotate_points_with_trig(points, cosine, sine)?);
    }
    Ok(())
}

pub(crate) mod vline;

mod sweeps;
pub(crate) use sweeps::{
    lateral_honeycomb_sweeps, lateral_lattice_sweeps, quartercubic_sweeps, stars_sweeps,
};
