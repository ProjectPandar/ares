//! Brim.cpp painted and automatic ear areas and their exclusions.
use super::inner::{no_inner_hole_strip, reversed_holes};
use crate::SliceError;
use crate::geometry::{
    CoordinateScale, ExPolygon, JoinType, Point, Polygon, difference_ex, intersection_ex,
    offset_expolygons,
};

mod auto;
pub(crate) mod paths;

pub(crate) struct EarArea {
    pub(crate) area: Vec<ExPolygon>,
    pub(crate) forbidden: Vec<ExPolygon>,
    pub(crate) object_islands: Vec<ExPolygon>,
}

pub(crate) struct AreaParameters {
    pub(crate) outer_only: bool,
    pub(crate) gap: f32,
    pub(crate) width: f32,
    pub(crate) spacing: f32,
    pub(crate) resolution: f64,
    pub(crate) detection_length: i64,
    pub(crate) max_angle: f64,
}

pub(crate) struct PaintedParameters {
    pub(crate) outer_only: bool,
    pub(crate) gap: f32,
    pub(crate) spacing: f32,
    /// Config brim width already quantized to even brim flow widths and
    /// scaled (`Brim.cpp:445`); the `brim_width` of the inner branch
    /// (`:546`).
    pub(crate) width: f32,
    pub(crate) resolution: f64,
    pub(crate) scale: CoordinateScale,
    /// Ear centres already mapped into the `source` (mesh-centred
    /// lslices) space, each with its `head_front_radius` in millimetres.
    pub(crate) points: Vec<([f32; 2], f32)>,
    /// Raw bottom lslices (`raw_outline`, Brim.cpp:363) for island
    /// matching during the snap.
    pub(crate) raw_outline: Vec<ExPolygon>,
    /// `Some(efc_outline)` when the gate `:56-62` is open; the
    /// lazily-built EFC-adjusted outline is the caller's single
    /// computation (Brim.cpp:364-367/:112-118).
    pub(crate) efc_outline: Option<Vec<ExPolygon>>,
}

/// `Brim.cpp:419-425`: the raw-radius, 24-sided painted ear circle;
/// `Point.hpp:208` rounds the disc offsets before centre translation.
fn ear_disc(center_x: i64, center_y: i64, size: i64) -> Polygon {
    Polygon::new(
        (0..24)
            .map(|index| {
                let angle = 2.0 * std::f64::consts::PI * f64::from(index) / 24.0;
                Point::new(
                    center_x + (size as f64 * angle.cos()).round() as i64,
                    center_y + (size as f64 * angle.sin()).round() as i64,
                )
            })
            .collect(),
    )
}

/// `Brim.cpp:105-125`: ordered segment projection, with the unquantized
/// distance and truncating candidate of `Line.hpp:45-73`.
fn closest_point_on_expolygons(polygons: &[ExPolygon], from: Point) -> Option<Point> {
    let mut best: Option<(f64, Point)> = None;
    let lines = polygons
        .iter()
        .flat_map(|polygon| std::iter::once(polygon.contour()).chain(polygon.holes()))
        .flat_map(Polygon::lines);
    for line in lines {
        let distance = line.distance_to_squared(from);
        let closer = best.is_none_or(|(previous, _)| distance < previous);
        if !closer {
            continue;
        }
        let vx = (line.b.x() - line.a.x()) as f64;
        let vy = (line.b.y() - line.a.y()) as f64;
        let length_squared = vx * vx + vy * vy;
        let candidate = if length_squared == 0.0 {
            line.a
        } else {
            let t = ((from.x() - line.a.x()) as f64 * vx + (from.y() - line.a.y()) as f64 * vy)
                / length_squared;
            if t <= 0.0 {
                line.a
            } else if t >= 1.0 {
                line.b
            } else {
                Point::new(
                    (line.a.x() as f64 + t * vx) as i64,
                    (line.a.y() as f64 + t * vy) as i64,
                )
            }
        };
        best = Some((distance, candidate));
    }
    best.map(|(_, point)| point)
}

/// `find_containing_expolygon_index` (Brim.cpp:84-96): first lslices
/// island containing the point; `ExPolygon::contains` excludes the
/// holes (ExPolygon.cpp), so a centre inside a hole matches no island.
fn find_containing_expolygon_index(polygons: &[ExPolygon], from: Point) -> Option<usize> {
    polygons.iter().position(|polygon| {
        polygon.contour().contains(&from)
            && !polygon.holes().iter().any(|hole| hole.contains(&from))
    })
}

/// `closest_point_on_matching_island` (Brim.cpp:99-108): snap inside the
/// matched island's EFC intersection, else on the whole EFC outline.
fn closest_point_on_matching_island(
    raw_outline: &[ExPolygon],
    efc_outline: &[ExPolygon],
    from: Point,
) -> Result<Option<Point>, SliceError> {
    if let Some(index) = find_containing_expolygon_index(raw_outline, from) {
        let island_outline =
            intersection_ex(efc_outline, &raw_outline[index..index + 1]).map_err(geometry_error)?;
        if !island_outline.is_empty() {
            return Ok(closest_point_on_expolygons(&island_outline, from));
        }
    }
    Ok(closest_point_on_expolygons(efc_outline, from))
}

pub(crate) fn painted(
    source: &[ExPolygon],
    parameters: PaintedParameters,
) -> Result<EarArea, SliceError> {
    let PaintedParameters {
        outer_only,
        gap,
        spacing,
        width,
        resolution,
        scale,
        points,
        raw_outline,
        efc_outline,
    } = parameters;
    let factor = scale.factor();
    // Brim.cpp:426-452: project each centre to an EFC outline segment;
    // the same raw-radius disc is used by the outer and inner call sites.
    let mut centers = Vec::with_capacity(points.len());
    for &(center, _) in &points {
        let mut pt = Point::new(
            (f64::from(center[0]) / factor) as i64,
            (f64::from(center[1]) / factor) as i64,
        );
        let snapped = match efc_outline.as_ref() {
            Some(efc) if !efc.is_empty() => {
                closest_point_on_matching_island(&raw_outline, efc, pt)?
            }
            _ => None,
        };
        if let Some(closest) = snapped {
            pt = closest;
        }
        centers.push(pt);
    }
    let mut result = Vec::new();
    let mut forbidden = Vec::new();
    for poly in source {
        let contour = ExPolygon::new(poly.contour().clone(), Vec::new());
        let inner = offset_expolygons(&[contour], gap, JoinType::Round, resolution)
            .map_err(geometry_error)?;
        let mut discs = Vec::new();
        for (&(_, radius), &pt) in points.iter().zip(&centers) {
            let size_ear = (f64::from(radius) / factor) as i64;
            discs.push(ExPolygon::new(
                ear_disc(pt.x(), pt.y(), size_ear),
                Vec::new(),
            ));
        }
        // :544: append(brim_area_object, diff_ex(outerExpoly, innerExpoly)).
        result.extend(difference_ex(&discs, &inner).map_err(geometry_error)?);
        let holes = reversed_holes(poly);
        if outer_only {
            forbidden.extend(no_inner_hole_strip(&holes, spacing)?);
        } else if !holes.is_empty() {
            // :602-607: the painted inner call site.
            // :547 offset_ex with no joinType falls back to
            // DefaultJoinType jtMiter / DefaultMiterLimit 3
            // (ClipperUtils.hpp:19/331); only the outer arm at :533 pins
            // jtRound/SCALED_RESOLUTION. The per-hole ExPolygon list is
            // equivalent to upstream's single Polygons union as long as
            // holes never overlap (first-layer lslices holes are
            // disjoint).
            let inset = offset_expolygons(&holes, -width - gap, JoinType::Miter, 3.0)
                .map_err(geometry_error)?;
            let mut inner_discs = Vec::new();
            for (&(_, radius), &pt) in points.iter().zip(&centers) {
                let size_ear = (f64::from(radius) / factor) as i64;
                inner_discs.push(ExPolygon::new(
                    ear_disc(pt.x(), pt.y(), size_ear),
                    Vec::new(),
                ));
            }
            let ring = difference_ex(&inner_discs, &inset).map_err(geometry_error)?;
            // :553-554: intersection(diff(outer, inner), holes_rev).
            result.extend(intersection_ex(&ring, &holes).map_err(geometry_error)?);
        }
    }
    finish(source, (gap, resolution), result, forbidden)
}

pub(crate) fn area(
    source: &[ExPolygon],
    parameters: AreaParameters,
) -> Result<EarArea, SliceError> {
    let AreaParameters {
        outer_only,
        gap,
        width,
        spacing,
        resolution,
        detection_length,
        max_angle,
    } = parameters;
    let mut result = Vec::new();
    let mut forbidden = Vec::new();
    for poly in source {
        let contour = ExPolygon::new(poly.contour().clone(), Vec::new());
        let inner = offset_expolygons(&[contour], gap, JoinType::Round, resolution)
            .map_err(geometry_error)?;
        let radius = (width - gap - spacing) as i64;
        let outer = auto::make_auto(&inner, radius, detection_length, max_angle, true);
        result.extend(difference_ex(&outer, &inner).map_err(geometry_error)?);
        let holes = reversed_holes(poly);
        if outer_only {
            forbidden.extend(no_inner_hole_strip(&holes, spacing)?);
            continue;
        }
        let inset = offset_expolygons(&holes, -width - gap, JoinType::Round, resolution)
            .map_err(geometry_error)?;
        let ear_source =
            offset_expolygons(&holes, -gap, JoinType::Round, resolution).map_err(geometry_error)?;
        let ears = auto::make_auto(&ear_source, radius, detection_length, max_angle, false);
        let inner_ears = difference_ex(&ears, &inset).map_err(geometry_error)?;
        result.extend(intersection_ex(&inner_ears, &holes).map_err(geometry_error)?);
    }
    finish(source, (gap, resolution), result, forbidden)
}

fn finish(
    source: &[ExPolygon],
    (gap, resolution): (f32, f64),
    area: Vec<ExPolygon>,
    mut forbidden: Vec<ExPolygon>,
) -> Result<EarArea, SliceError> {
    // Brim.cpp:617-618: append the object footprint after any hole strips.
    let object_islands =
        offset_expolygons(source, gap, JoinType::Round, resolution).map_err(geometry_error)?;
    forbidden.extend(object_islands.iter().cloned());
    Ok(EarArea {
        area,
        forbidden,
        object_islands,
    })
}

fn geometry_error(_: crate::geometry::ClipperError) -> SliceError {
    SliceError::InvalidInput("brim generation failed".into())
}
