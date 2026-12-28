//! `AvoidCrossingPerimeters::init_layer` safe zone (`:1317-1347`) and
//! `any_expolygon_contains` (`:738-760`).
use crate::geometry::{
    BoundingBox, ClipperError, Coord, EdgeGrid, ExPolygon, JoinType, Point, offset_expolygons,
};
use crate::project_slice::gcode_emit::motion::state::AvoidCrossingGeometry;

const MITER_LIMIT: f64 = 3.0;
/// `SCALED_EPSILON`: `scale_(EPSILON)` at the fixed 1e-6 lattice.
const SCALED_EPSILON: i64 = 100;
/// `coord_t(scale_(1.))` at the fixed 1e-6 lattice.
const GRID_RESOLUTION: Coord = 1_000_000;

#[derive(Clone)]
pub(super) struct SafeZone {
    polygons: Vec<ExPolygon>,
    bboxes: Vec<BoundingBox>,
    grid: EdgeGrid,
}

/// `init_layer` safe zone (`AvoidCrossingPerimeters.cpp:1324-1346`): inset
/// the layer slices by `-external_perimeter_width * coeff` in the untruncated
/// scaled float, trying 0.6/0.5/0.45 until non-empty, then build the per
/// polygon bboxes and the layer edge grid.
pub(super) fn build(
    geometry: &AvoidCrossingGeometry<'_>,
) -> Result<Option<SafeZone>, ClipperError> {
    for coeff in [0.6_f32, 0.5, 0.45] {
        let offset = offset_expolygons(
            geometry.layer_slices,
            -(geometry.external_perimeter_width * coeff),
            JoinType::Miter,
            MITER_LIMIT,
        )?;
        if offset.is_empty() {
            continue;
        }
        let bboxes = offset
            .iter()
            .map(|expolygon| {
                BoundingBox::from_expolygon(expolygon).expect("offset layer slices have a contour")
            })
            .collect::<Vec<_>>();
        let slice_bounds = BoundingBox::from_expolygons(geometry.layer_slices)
            .expect("non-empty offset implies non-empty layer slices")
            .inflated(SCALED_EPSILON);
        let contours = offset
            .iter()
            .flat_map(|expolygon| std::iter::once(expolygon.contour()).chain(expolygon.holes()))
            .map(|polygon| polygon.points());
        let grid = EdgeGrid::new_from_contours(
            contours,
            slice_bounds.min(),
            slice_bounds.max(),
            GRID_RESOLUTION,
        )?;
        return Ok(Some(SafeZone {
            polygons: offset,
            bboxes,
            grid,
        }));
    }
    Ok(None)
}

impl SafeZone {
    /// `any_expolygon_contains` (`AvoidCrossingPerimeters.cpp:738-760`) for a
    /// travel segment: both endpoints must lie in the layer grid bbox, no
    /// stored boundary edge may intersect the segment, and one polygon must
    /// contain both endpoints in its bbox and the start point through the
    /// shared `ExPolygon::contains` rule.
    pub(super) fn contains(&self, start: Point, end: Point) -> bool {
        let (min, max) = self.grid.bounds();
        let in_grid = |point: Point| {
            point.x() >= min.x()
                && point.y() >= min.y()
                && point.x() <= max.x()
                && point.y() <= max.y()
        };
        if !in_grid(start) || !in_grid(end) {
            return false;
        }
        let mut intersects = false;
        let _ = self
            .grid
            .visit_cells_intersecting_line(start, end, |_, _, edges| {
                for &edge in edges {
                    let (segment_start, segment_end) = self.grid.segment(edge);
                    if super::segments_intersect(segment_start, segment_end, start, end) {
                        intersects = true;
                        return false;
                    }
                }
                true
            });
        if intersects {
            return false;
        }
        self.polygons
            .iter()
            .zip(&self.bboxes)
            .any(|(polygon, bbox)| {
                bbox.contains(start) && bbox.contains(end) && polygon.contains(&start)
            })
    }
}
