//! Precise Seam strong modifiers (`GCode/PreciseSeam.cpp`,
//! `GCode/PreciseSeam.hpp`): helper volumes that decide where the seam goes
//! on external perimeters. Design: `docs/HLSD/precise-seam.md`.

mod bind;
mod cache;
mod extract;
mod insert;
mod warnings;
mod weak;

use crate::{
    SliceError,
    geometry::{BoundingBox, CoordinateScale, ExPolygon, Point, Polyline},
    project::PreciseSeamType,
};

pub(in crate::project_slice) use cache::modifier_slices;
pub(in crate::project_slice) use warnings::{ModifierKey, PreciseSeamWarnings};

/// One strong precise-seam volume: its mode plus one region list per
/// object layer (`SeamPlacer.cpp:2138-2141` cache shape).
pub(in crate::project_slice) struct StrongModifier {
    pub(super) mode: PreciseSeamType,
    pub(super) key: ModifierKey,
    pub(super) layers: Vec<ModifierRegions>,
}

pub(in crate::project_slice) use insert::insert_strong_seam_point;

/// One weak precise-seam volume: its mode plus one region list per
/// object layer (`SeamPlacer.cpp:2138-2147` cache shape). Weak lists
/// are in application order (reversed model order,
/// `PreciseSeam.cpp:549-566`).
pub(in crate::project_slice) struct WeakModifier {
    pub(super) mode: PreciseSeamType,
    pub(super) key: ModifierKey,
    pub(super) layers: Vec<ModifierRegions>,
}

pub(in crate::project_slice) use weak::{WeakModifierSegment, apply_weak_zones};

/// `SeamPlacer.cpp:524-533,687-710`: normalize the candidate polygon,
/// insert the strong seam point when a strong modifier hits, else
/// collect weak zones into the same polygon. Returns the strong
/// point plus the weak segments (empty when strong hit).
pub(in crate::project_slice) fn prepare_precise_polygon(
    (strong, weak): (&[StrongModifier], &[WeakModifier]),
    points: &mut Vec<Point>,
    layer_id: usize,
    scale: CoordinateScale,
    warnings: &PreciseSeamWarnings,
) -> Result<(Option<Point>, Vec<WeakModifierSegment>), SliceError> {
    normalize_precise_polygon(points);
    let prepared = PreparedPerimeter::new(points);
    let precise_point = insert_strong_seam_point(strong, points, &prepared, layer_id, warnings)?;
    if precise_point.is_some() {
        return Ok((precise_point, Vec::new()));
    }
    let weak_segments =
        weak::collect_weak_modifier_segments(weak, points, &prepared, (layer_id, scale, warnings))?;
    Ok((None, weak_segments))
}

/// `SeamPlacer.cpp:524-533`: extrusion loops repeat their start point;
/// remove only consecutive duplicates (preserving distinct visits to a
/// self-touching contour point) and the closing repeat.
fn normalize_precise_polygon(points: &mut Vec<Point>) {
    points.dedup();
    while points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
}

/// Squared on-edge tolerance in coordinate units: Clipper truncates cuts to
/// whole units, under 1 unit per axis, so under sqrt(2) from the edge
/// (squared < 2); 2.5 keeps a margin. Independent of the coordinate scale.
/// (`PreciseSeam.cpp:71-73`.)
pub(super) const MACHINE_PRECISION_SQUARED: f64 = 2.5;

/// Snapping radius for point insertion, shared by every rule that must
/// match insertion. Deliberately in scaled units (1 um on the single 1e-6
/// coordinate scale; ARD-0130). (`PreciseSeam.cpp:75-77`.)
pub(super) const TOLERANCE_LINEAR: i64 = 1000;
pub(super) const TOLERANCE_SQUARED: i64 = TOLERANCE_LINEAR * TOLERANCE_LINEAR;

/// Geometry and its exterior bounds prepared together, then treated as
/// read-only (`PreciseSeam.hpp:19-29`).
pub(super) struct ModifierRegion {
    pub(super) polygon: ExPolygon,
    pub(super) bounds: BoundingBox,
}

impl ModifierRegion {
    fn new(polygon: ExPolygon) -> Self {
        let bounds = BoundingBox::from_expolygon(&polygon).unwrap_or_else(|| {
            BoundingBox::new(
                Point::new(i64::MAX, i64::MAX),
                Point::new(i64::MIN, i64::MIN),
            )
        });
        Self { polygon, bounds }
    }
}

pub(super) type ModifierRegions = Vec<ModifierRegion>;

/// Move sliced geometry into the cache without detaching holes or changing
/// layer indices (`PreciseSeam.cpp:29-47`).
pub(super) fn prepare_modifier_regions(regions: Vec<ExPolygon>) -> ModifierRegions {
    regions.into_iter().map(ModifierRegion::new).collect()
}

/// A perimeter prepared against the immutable polygon, before insertion
/// shifts its edge indices (`PreciseSeam.hpp:57-73`,
/// `PreciseSeam.cpp:49-65`).
pub(in crate::project_slice) struct PreparedPerimeter {
    pub(super) points: Vec<Point>,
    pub(super) bounds: BoundingBox,
    pub(super) line: Polyline,
    pub(super) valid: bool,
}

impl PreparedPerimeter {
    pub(in crate::project_slice) fn new(source: &[Point]) -> Self {
        let points = source.to_vec();
        let count = points.len();
        let valid = count >= 3 && (0..count).all(|edge| points[edge] != points[(edge + 1) % count]);
        let bounds = valid
            .then(|| BoundingBox::from_points(points.iter().copied()))
            .flatten();
        let Some(bounds) = bounds else {
            return Self {
                points,
                bounds: BoundingBox::new(Point::new(0, 0), Point::new(0, 0)),
                line: Polyline::new(Vec::new()),
                valid: false,
            };
        };
        // Close the open polyline explicitly; prepare its storage once for
        // all modifier queries.
        let mut line_points = Vec::with_capacity(count + 1);
        line_points.extend_from_slice(&points);
        line_points.push(points[0]);
        Self {
            points,
            bounds,
            line: Polyline::new(line_points),
            valid: true,
        }
    }
}

/// A vertex is represented by its outgoing edge and parameter zero,
/// including vertex 0 (`PreciseSeam.hpp:75-79`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PerimeterPosition {
    pub(super) edge_index: usize,
    pub(super) parameter: f64,
}

/// Prepared against the immutable perimeter, before insertion shifts its
/// edge indices (`PreciseSeam.hpp:81-86`).
#[derive(Clone, Copy, Debug)]
pub(super) struct StrongSeamTarget {
    pub(super) point: Point,
    pub(super) edge_index: usize,
}

/// One bound source edge per polyline interval (`PreciseSeam.hpp:88-98`).
#[derive(Clone, Debug)]
pub(super) struct PerimeterSegment {
    pub(super) points: Vec<Point>,
    pub(super) edge_indices: Vec<usize>,
    pub(super) begin: PerimeterPosition,
    pub(super) end: PerimeterPosition,
    pub(super) strong_target: Option<StrongSeamTarget>,
    /// Scaled arc length, calculated only for Center or comparison of
    /// multiple strong segments.
    pub(super) length: f64,
}

/// Clipped fragments whose binding failed; one segment may consist of
/// several fragments (`PreciseSeam.hpp:100-107`).
#[derive(Clone, Debug)]
pub(super) struct SegmentExtraction {
    pub(super) segments: Vec<PerimeterSegment>,
    pub(super) full_containment: bool,
    pub(super) valid: bool,
    pub(super) discarded_fragments: usize,
}

impl Default for SegmentExtraction {
    fn default() -> Self {
        Self {
            segments: Vec::new(),
            full_containment: false,
            valid: true,
            discarded_fragments: 0,
        }
    }
}
