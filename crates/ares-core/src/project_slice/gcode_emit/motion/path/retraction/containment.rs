//! Cached exact-integer BVH + Y-slab containment pre-filter for
//! `open_polyline_inside_expolygon` on per-layer internal surfaces and support islands.
//! Guarantees 100% identical boolean results to Clipper2 `clip_open(Difference)` by
//! deciding strictly-interior / strictly-exterior polylines (> 8 coord units from every
//! boundary edge) in O(log E) and delegating near-boundary cases to Clipper2.

mod build;

use build::{
    IntBvhNode, IntSeg, MARGIN, STRICT_DIST_SQ, build_bvh, build_y_slabs, dist_sq_pts,
    point_seg_dist_sq, push_poly_edges, segments_within_sq,
};

use crate::geometry::{
    BoundingBox, ExPolygon, Point, Polyline, clip_clipper_expolygons_with_subject_bbox,
    difference_open_polylines, open_polyline_inside_expolygon,
};
use crate::project_slice::region_slices::{RegionSurface, RegionSurfaceKind};

#[derive(Clone, Copy, PartialEq, Eq)]
enum PointClass {
    StrictlyInside,
    StrictlyOutside,
    NearBoundary,
}

struct ExPolyContainmentIndex {
    empty_contour: bool,
    contour_bbox: [i64; 4],
    nodes: Vec<IntBvhNode>,
    edges: Vec<IntSeg>,
    slab_min_y: i64,
    slab_height: i64,
    slab_count: usize,
    slab_offsets: Vec<u32>,
    slab_indices: Vec<u32>,
}

impl ExPolyContainmentIndex {
    fn build(expoly: &ExPolygon) -> Self {
        let c_pts = expoly.contour().points();
        let Some(&first) = c_pts.first() else {
            return Self {
                empty_contour: true,
                contour_bbox: [0; 4],
                nodes: Vec::new(),
                edges: Vec::new(),
                slab_min_y: 0,
                slab_height: 1,
                slab_count: 0,
                slab_offsets: Vec::new(),
                slab_indices: Vec::new(),
            };
        };
        let mut cb = [first.x(), first.y(), first.x(), first.y()];
        for pt in &c_pts[1..] {
            cb[0] = cb[0].min(pt.x());
            cb[1] = cb[1].min(pt.y());
            cb[2] = cb[2].max(pt.x());
            cb[3] = cb[3].max(pt.y());
        }
        let total_hint = c_pts.len()
            + expoly
                .holes()
                .iter()
                .map(|h| h.points().len())
                .sum::<usize>();
        let mut raw = Vec::with_capacity(total_hint);
        push_poly_edges(expoly.contour(), &mut raw);
        for hole in expoly.holes() {
            push_poly_edges(hole, &mut raw);
        }
        let mut nodes = Vec::with_capacity((raw.len() / 3).max(1));
        let mut edges = Vec::with_capacity(raw.len());
        if !raw.is_empty() {
            build_bvh(&mut nodes, &mut edges, &mut raw);
        }
        let (slab_min_y, slab_height, slab_count, slab_offsets, slab_indices) =
            build_y_slabs(&edges);
        Self {
            empty_contour: false,
            contour_bbox: cb,
            nodes,
            edges,
            slab_min_y,
            slab_height,
            slab_count,
            slab_offsets,
            slab_indices,
        }
    }

    #[inline]
    fn contains_open_polyline(
        &self,
        travel: &Polyline,
        clip: &ExPolygon,
        subject_bbox_padding: Option<i64>,
    ) -> bool {
        let pts = travel.points();
        let Some(&first) = pts.first() else {
            return true;
        };
        let (mut s_min_x, mut s_max_x) = (first.x(), first.x());
        let (mut s_min_y, mut s_max_y) = (first.y(), first.y());
        for pt in &pts[1..] {
            s_min_x = s_min_x.min(pt.x());
            s_max_x = s_max_x.max(pt.x());
            s_min_y = s_min_y.min(pt.y());
            s_max_y = s_max_y.max(pt.y());
        }
        if s_min_x == s_max_x && s_min_y == s_max_y {
            return true;
        }
        let travel_bounds =
            BoundingBox::new(Point::new(s_min_x, s_min_y), Point::new(s_max_x, s_max_y));
        if self.empty_contour {
            if clip.holes().is_empty() {
                return false;
            }
            return clipper_contains_open_polyline(
                travel,
                clip,
                travel_bounds,
                subject_bbox_padding,
            );
        }
        if s_min_x < self.contour_bbox[0]
            || s_max_x > self.contour_bbox[2]
            || s_min_y < self.contour_bbox[1]
            || s_max_y > self.contour_bbox[3]
        {
            return false;
        }
        if !self.edges.is_empty()
            && pts.len() >= 2
            && let Some(decided) = self.fast_polyline_decision(pts)
        {
            return decided;
        }
        clipper_contains_open_polyline(travel, clip, travel_bounds, subject_bbox_padding)
    }

    #[inline]
    fn fast_polyline_decision(&self, pts: &[Point]) -> Option<bool> {
        let d0_sq = dist_sq_pts(pts[0], pts[1]);
        let s0 = self.classify_point(pts[0]);
        if s0 == PointClass::StrictlyOutside && d0_sq >= 256.0 {
            return Some(false);
        }
        let last = pts[pts.len() - 1];
        let prev = pts[pts.len() - 2];
        let dk_sq = dist_sq_pts(prev, last);
        if dk_sq >= 256.0 && self.classify_point(last) == PointClass::StrictlyOutside {
            return Some(false);
        }
        if pts.len() == 2 && d0_sq >= 1024.0 {
            let mid = Point::new(
                pts[0].x() + (pts[1].x() - pts[0].x()) / 2,
                pts[0].y() + (pts[1].y() - pts[0].y()) / 2,
            );
            if self.classify_point(mid) == PointClass::StrictlyOutside {
                return Some(false);
            }
        }
        if s0 == PointClass::StrictlyInside
            && !pts
                .windows(2)
                .any(|pair| self.any_edge_within_margin(pair[0], pair[1]))
        {
            return Some(true);
        }
        None
    }

    #[inline]
    fn classify_point(&self, pt: Point) -> PointClass {
        let (px, py) = (pt.x(), pt.y());
        if self.slab_count == 0 || py < self.slab_min_y {
            return PointClass::StrictlyOutside;
        }
        let slab = ((py - self.slab_min_y) / self.slab_height) as usize;
        if slab >= self.slab_count {
            return PointClass::StrictlyOutside;
        }
        let start = self.slab_offsets[slab] as usize;
        let end = self.slab_offsets[slab + 1] as usize;
        let mut crossings = 0_u32;
        for &idx in &self.slab_indices[start..end] {
            let e = &self.edges[idx as usize];
            if py < e.min_y - MARGIN || py > e.max_y + MARGIN || px > e.max_x + MARGIN {
                continue;
            }
            let spans_y = (e.ay <= py && py < e.by) || (e.by <= py && py < e.ay);
            if px < e.min_x - MARGIN {
                crossings ^= u32::from(spans_y);
                continue;
            }
            if point_seg_dist_sq(px, py, e) <= STRICT_DIST_SQ {
                return PointClass::NearBoundary;
            }
            if spans_y {
                crossings ^= edge_crosses_ray(px, py, e);
            }
        }
        if crossings & 1 == 1 {
            PointClass::StrictlyInside
        } else {
            PointClass::StrictlyOutside
        }
    }

    #[inline]
    fn any_edge_within_margin(&self, a: Point, b: Point) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        let query = MarginQuery {
            a,
            b,
            q: [
                a.x().min(b.x()) - MARGIN,
                a.y().min(b.y()) - MARGIN,
                a.x().max(b.x()) + MARGIN,
                a.y().max(b.y()) + MARGIN,
            ],
            dx: (b.x() - a.x()) as i128,
            dy: (b.y() - a.y()) as i128,
        };
        self.visit_within(0, &query)
    }

    fn visit_within(&self, node_idx: usize, query: &MarginQuery) -> bool {
        let node = self.nodes[node_idx];
        if node.bounds[2] < query.q[0]
            || node.bounds[0] > query.q[2]
            || node.bounds[3] < query.q[1]
            || node.bounds[1] > query.q[3]
        {
            return false;
        }
        let rx0 = node.bounds[0] - MARGIN;
        let ry0 = node.bounds[1] - MARGIN;
        let rx1 = node.bounds[2] + MARGIN;
        let ry1 = node.bounds[3] + MARGIN;
        let xmax = if query.dy >= 0 { rx1 } else { rx0 };
        let ymax = if query.dx <= 0 { ry1 } else { ry0 };
        if (xmax - query.a.x()) as i128 * query.dy - (ymax - query.a.y()) as i128 * query.dx < 0 {
            return false;
        }
        let xmin = if query.dy >= 0 { rx0 } else { rx1 };
        let ymin = if query.dx <= 0 { ry0 } else { ry1 };
        if (xmin - query.a.x()) as i128 * query.dy - (ymin - query.a.y()) as i128 * query.dx > 0 {
            return false;
        }
        if node.count > 0 {
            let start = node.offset as usize;
            return self.edges[start..start + node.count as usize]
                .iter()
                .any(|e| segments_within_sq(query.a, query.b, e));
        }
        self.visit_within(node_idx + 1, query) || self.visit_within(node.offset as usize, query)
    }
}

struct MarginQuery {
    a: Point,
    b: Point,
    q: [i64; 4],
    dx: i128,
    dy: i128,
}

#[inline]
fn edge_crosses_ray(px: i64, py: i64, e: &IntSeg) -> u32 {
    let (x0, y0, x1, y1) = if e.ay < e.by {
        (e.ax, e.ay, e.bx, e.by)
    } else {
        (e.bx, e.by, e.ax, e.ay)
    };
    let lhs = (x0 - px) as i128 * (y1 - y0) as i128 + (py - y0) as i128 * (x1 - x0) as i128;
    u32::from(lhs > 0)
}

#[derive(Default)]
pub(in crate::project_slice::gcode_emit) struct ContainmentCache {
    internal_key: (usize, usize),
    internal_entries: Vec<(usize, ExPolyContainmentIndex)>,
    support_key: (usize, usize, usize, usize),
    support_entries: Vec<ExPolyContainmentIndex>,
}

impl ContainmentCache {
    pub(in crate::project_slice::gcode_emit) fn clear(&mut self) {
        self.internal_key = (0, 0);
        self.internal_entries.clear();
        self.support_key = (0, 0, 0, 0);
        self.support_entries.clear();
    }

    pub(super) fn inside_internal_surfaces(
        &mut self,
        surfaces: &[&RegionSurface],
        travel: &Polyline,
        scaled_epsilon: i64,
    ) -> bool {
        let key = (
            surfaces
                .first()
                .map_or(0, |&s| std::ptr::from_ref(s) as usize),
            surfaces.len(),
        );
        if self.internal_key != key {
            self.internal_key = key;
            self.rebuild_internal_entries(surfaces);
        }
        self.internal_entries.iter().any(|(i, index)| {
            let (_, region, ..) = surfaces[*i].as_parts();
            index.contains_open_polyline(travel, region, Some(scaled_epsilon))
        })
    }

    fn rebuild_internal_entries(&mut self, surfaces: &[&RegionSurface]) {
        self.internal_entries.clear();
        for (i, &surface) in surfaces.iter().enumerate() {
            let (kind, region, ..) = surface.as_parts();
            if matches!(
                kind,
                RegionSurfaceKind::Internal
                    | RegionSurfaceKind::InternalSolid
                    | RegionSurfaceKind::InternalBridge
                    | RegionSurfaceKind::InternalVoid
            ) {
                self.internal_entries
                    .push((i, ExPolyContainmentIndex::build(region)));
            }
        }
    }

    pub(super) fn inside_support_areas(
        &mut self,
        islands: &[ExPolygon],
        tree_base: Option<&[ExPolygon]>,
        travel: &Polyline,
    ) -> bool {
        let tb = tree_base.unwrap_or(&[]);
        let key = (
            islands.as_ptr() as usize,
            islands.len(),
            tb.as_ptr() as usize,
            tb.len(),
        );
        if self.support_key != key {
            self.support_key = key;
            self.support_entries.clear();
            self.support_entries.reserve(islands.len() + tb.len());
            for poly in islands.iter().chain(tb.iter()) {
                self.support_entries
                    .push(ExPolyContainmentIndex::build(poly));
            }
        }
        islands
            .iter()
            .chain(tb.iter())
            .zip(&self.support_entries)
            .any(|(poly, index)| index.contains_open_polyline(travel, poly, None))
    }
}

/// `RetractWhenCrossingPerimeters.cpp:41-59` pre-clips internal surfaces against
/// `bbox_travel.offset(SCALED_EPSILON)` before `diff_pl`; `ExPolygon::contains`
/// (`ExPolygon.cpp:87-96`, support islands) skips that pre-clip.
fn clipper_contains_open_polyline(
    travel: &Polyline,
    clip: &ExPolygon,
    travel_bounds: BoundingBox,
    subject_bbox_padding: Option<i64>,
) -> bool {
    let Some(padding) = subject_bbox_padding else {
        return open_polyline_inside_expolygon(travel, clip).unwrap();
    };
    let clipped = clip_clipper_expolygons_with_subject_bbox(
        std::slice::from_ref(clip),
        travel_bounds.inflated(padding),
    );
    if clipped.is_empty() {
        return false;
    }
    difference_open_polylines(std::slice::from_ref(travel), &clipped)
        .unwrap()
        .is_empty()
}
