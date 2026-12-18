//! `FillLightning::Node` convertToPolylines + geometry helpers
//! (`TreeNode.cpp`), split from `tree_node.rs` for the <400 LOC rule.

use crate::geometry::point_in_polygon;
use crate::geometry::{
    ClipperError, Coord, EdgeGrid, Point, Polygon, Polyline, intersection_open_polylines,
};

use super::distance_field::point_hash;
use super::tree_node::NodeSPtr;
use crate::fill::rectilinear::rng::Mt19937_64;

struct FrozenNode {
    p: Point,
    child_start: u32,
    child_len: u32,
}

/// Immutable arena snapshot of a layer's lightning trees (`Send + Sync`).
pub(super) struct FrozenLayer {
    nodes: Vec<FrozenNode>,
    children: Vec<u32>,
    roots: Vec<u32>,
}

impl FrozenLayer {
    pub(super) fn from_roots(tree_roots: &[NodeSPtr]) -> Self {
        let mut layer = Self {
            nodes: Vec::with_capacity(tree_roots.len() * 4),
            children: Vec::with_capacity(tree_roots.len() * 4),
            roots: Vec::with_capacity(tree_roots.len()),
        };
        for root in tree_roots {
            let id = layer.freeze_node(root);
            layer.roots.push(id);
        }
        layer
    }

    fn freeze_node(&mut self, node: &NodeSPtr) -> u32 {
        let id = self.nodes.len() as u32;
        let borrowed = node.borrow();
        let p = borrowed.p;
        let child_len = borrowed.children.len() as u32;
        self.nodes.push(FrozenNode {
            p,
            child_start: 0,
            child_len,
        });
        if child_len == 0 {
            return id;
        }
        let mut child_ids = Vec::with_capacity(child_len as usize);
        for child in &borrowed.children {
            child_ids.push(self.freeze_node(child));
        }
        drop(borrowed);
        let child_start = self.children.len() as u32;
        self.children.extend(child_ids);
        self.nodes[id as usize].child_start = child_start;
        id
    }

    /// `convertToLines` — emit the tree polylines clipped to the outline.
    pub(super) fn convert_to_lines(
        &self,
        limit_to_outline: &[Polygon],
        line_overlap: Coord,
    ) -> Result<Vec<Polyline>, ClipperError> {
        if self.roots.is_empty() {
            return Ok(Vec::new());
        }
        let mut result_lines = Vec::new();
        for &root in &self.roots {
            let mut tree_lines = vec![Polyline::new(Vec::new())];
            let mut rng = Mt19937_64::with_seed(point_hash(self.nodes[root as usize].p));
            self.convert_rec(root, 0, &mut tree_lines, &mut rng);
            remove_junction_overlap(&mut tree_lines, line_overlap);
            result_lines.extend(tree_lines);
        }
        intersection_open_polylines(&result_lines, limit_to_outline)
    }

    fn convert_rec(
        &self,
        node_id: u32,
        long_line_idx: usize,
        output: &mut Vec<Polyline>,
        rng: &mut Mt19937_64,
    ) {
        let node = &self.nodes[node_id as usize];
        let p = node.p;
        let child_len = node.child_len as usize;
        if child_len == 0 {
            output[long_line_idx].points_mut().push(p);
            return;
        }
        let child_start = node.child_start as usize;
        let first_child_idx = (rng.next() as usize) % child_len;
        self.convert_rec(
            self.children[child_start + first_child_idx],
            long_line_idx,
            output,
            rng,
        );
        output[long_line_idx].points_mut().push(p);
        for idx_offset in 1..child_len {
            let child_idx = (first_child_idx + idx_offset) % child_len;
            output.push(Polyline::new(Vec::new()));
            let child_line_idx = output.len() - 1;
            self.convert_rec(
                self.children[child_start + child_idx],
                child_line_idx,
                output,
                rng,
            );
            output[child_line_idx].points_mut().push(p);
        }
    }
}

/// `removeJunctionOverlap` — reduce each polyline's tail by `line_overlap`.
fn remove_junction_overlap(result_lines: &mut Vec<Polyline>, line_overlap: Coord) {
    let mut i = 0;
    while i < result_lines.len() {
        let pts = result_lines[i].points_mut();
        if pts.len() <= 1 {
            result_lines.swap_remove(i);
            continue;
        }
        trim_junction_tail_in_place(pts, line_overlap);
        if pts.len() <= 1 {
            result_lines.swap_remove(i);
        } else {
            i += 1;
        }
    }
}

fn trim_junction_tail_in_place(new_pts: &mut Vec<Point>, reduction: Coord) {
    let mut to_be_reduced = reduction;
    let mut a = *new_pts.last().unwrap();
    let mut idx = new_pts.len() as i64 - 2;
    while idx >= 0 {
        let b = new_pts[idx as usize];
        let ab_len = dist(a, b);
        if ab_len >= to_be_reduced {
            let (ax, ay) = (a.x() as f64, a.y() as f64);
            let (bx, by) = (b.x() as f64, b.y() as f64);
            let (dx, dy) = (bx - ax, by - ay);
            let t = to_be_reduced as f64 / ab_len as f64;
            *new_pts.last_mut().unwrap() =
                Point::new(a.x() + (dx * t) as Coord, a.y() + (dy * t) as Coord);
            break;
        }
        to_be_reduced -= ab_len;
        new_pts.pop();
        a = b;
        idx -= 1;
    }
}

/// `lineSegmentPolygonsIntersection` (TreeNode.cpp) — walk the outline locator
/// along `a→b`, preserving the source visitor's stored-point distance/update
/// sequence and final `within_max_dist` gate.
pub(super) fn line_segment_polygons_intersection(
    a: Point,
    b: Point,
    outline_locator: &EdgeGrid,
    within_max_dist: Coord,
) -> Option<Point> {
    let mut d2min = f64::MAX;
    let mut result = (0.0, 0.0);
    let _ = outline_locator.visit_cells_intersecting_line(a, b, |_row, _col, edges| {
        for &edge in edges {
            let (s1, s2) = outline_locator.segment(edge);
            // TreeNode.cpp supplies second endpoints as v1/v2, not differences.
            let Some(ip) = seg_seg_intersection(
                (s1.x() as f64, s1.y() as f64),
                (s2.x() as f64, s2.y() as f64),
                (a.x() as f64, a.y() as f64),
                (b.x() as f64, b.y() as f64),
            ) else {
                continue;
            };
            // TreeNode.cpp:166 tests the previous intersection, then saves ip.
            let d = (result.0 - b.x() as f64).powi(2) + (result.1 - b.y() as f64).powi(2);
            if d < d2min {
                d2min = d;
                result = ip;
            }
        }
        true
    });
    if d2min < (within_max_dist as f64) * (within_max_dist as f64) {
        let (x, y) = result;
        Some(Point::new(x.round() as Coord, y.round() as Coord))
    } else {
        None
    }
}

/// `Geometry::segment_segment_intersection` (Geometry.hpp:92) — f64 segments.
fn seg_seg_intersection(
    p1: (f64, f64),
    v1: (f64, f64),
    p2: (f64, f64),
    v2: (f64, f64),
) -> Option<(f64, f64)> {
    let mut denom = v1.0 * v2.1 - v2.0 * v1.1;
    if denom.abs() < 1e-4 {
        return None;
    }
    let s12 = (p1.0 - p2.0, p1.1 - p2.1);
    let mut s_numer = v1.0 * s12.1 - v1.1 * s12.0;
    let denom_pos = denom < 0.0;
    if denom_pos {
        denom = -denom;
        s_numer = -s_numer;
    }
    if s_numer < 0.0 {
        return None;
    }
    let mut t_numer = v2.0 * s12.1 - v2.1 * s12.0;
    if !denom_pos {
        t_numer = -t_numer;
    }
    if t_numer < 0.0 || s_numer > denom || t_numer > denom {
        return None;
    }
    let t = t_numer / denom;
    Some((p1.0 + t * v1.0, p1.1 + t * v1.1))
}

pub(super) fn dist(a: Point, b: Point) -> Coord {
    (((a.x() - b.x()) as f64).powi(2) + ((a.y() - b.y()) as f64).powi(2)).sqrt() as Coord
}

/// `inside` (TreeNode.cpp) — `PointInPolygon` parity over all polys, odd count.
pub(super) fn inside(polygons: &[Polygon], p: Point) -> bool {
    let mut count = 0;
    for poly in polygons {
        let r = point_in_polygon(p, poly.points());
        if r == -1 {
            return true;
        }
        count += r;
    }
    count % 2 == 1
}
