//! CGAL internal/Snapping/snap_vertices.h:762-1144, constant tolerances.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use super::super::self_intersection::exact_distance::{
    exact_collinear_f64, exact_compare_distance,
};
use super::kd::KdTree;
use super::{Cycle, Face, Point, distance_squared, dot, key, minus};

#[derive(Default)]
pub(super) struct Locks {
    pub vertices: HashSet<usize>,
    pub edges: HashSet<usize>,
}

#[derive(Clone, Copy)]
struct Corner {
    prev: usize,
    v: usize,
    next: usize,
    edge: usize,
    next_edge: usize,
}

fn point_cmp(a: Point, b: Point) -> Ordering {
    for axis in 0..3 {
        match a[axis].partial_cmp(&b[axis]).unwrap_or(Ordering::Equal) {
            Ordering::Equal => {}
            order => return order,
        }
    }
    Ordering::Equal
}

/// Corners at one position, in the order of their border edges
/// (`border_halfedges`): a snapped pair moves from its first corner.
fn groups(points: &[Point], cycles: &[Cycle]) -> Vec<Vec<Corner>> {
    let mut corners: Vec<Corner> = Vec::new();
    for cycle in cycles {
        for (i, edge) in cycle.iter().enumerate() {
            let next = cycle[(i + 1) % cycle.len()];
            corners.push(Corner {
                prev: edge.from,
                v: edge.to,
                next: next.to,
                edge: edge.id,
                next_edge: next.id,
            });
        }
    }
    corners.sort_unstable_by_key(|corner| corner.edge);
    let mut ids = HashMap::new();
    let mut groups: Vec<Vec<Corner>> = Vec::new();
    for corner in corners {
        let index = *ids.entry(key(points[corner.v])).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[index].push(corner);
    }
    // `Unique_positions` is a std::map ordered by Point (`snap_vertices.h:786-805`).
    groups.sort_by(|a, b| point_cmp(points[a[0].v], points[b[0].v]));
    groups
}

struct Pair {
    distance: f64,
    source: usize,
    target: usize,
}

fn choose_pairs(points: &[Point], groups: &[Vec<Corner>], tolerance: f64) -> Vec<Pair> {
    let upper = 0.5 * (tolerance + tolerance);
    let bound = upper * upper;
    let probes: Vec<Point> = groups.iter().map(|group| points[group[0].v]).collect();
    let tree = KdTree::new(probes.clone());
    let mut pairs = Vec::new();
    for (source, p) in probes.iter().copied().enumerate() {
        for target in tree.search(p, 2.0 * tolerance) {
            if target == source {
                continue;
            }
            let d = distance_squared(p, probes[target]);
            if d <= bound {
                pairs.push(Pair {
                    distance: d.min(bound),
                    source,
                    target,
                });
            }
        }
    }
    pairs
}

pub(super) fn positions(
    points: &mut [Point],
    faces: &[Face],
    cycles: &[Cycle],
    tolerance: f64,
) -> Locks {
    let groups = groups(points, cycles);
    let mut pairs = choose_pairs(points, &groups, tolerance);
    pairs.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    let mut locks = Locks::default();
    if pairs.is_empty() {
        return locks;
    }
    let mut incident = vec![Vec::new(); points.len()];
    for &[a, b, c] in faces {
        for (v, u, w) in [(a, b, c), (b, c, a), (c, a, b)] {
            incident[v].push((u, w));
        }
    }
    let mut source_used = vec![false; groups.len()];
    let mut target_used = vec![false; groups.len()];
    let mut selected = Vec::new();
    for pair in pairs {
        if source_used[pair.source] || target_used[pair.target] {
            continue;
        }
        source_used[pair.source] = true;
        target_used[pair.target] = true;
        snap_pair(
            points,
            &groups,
            &incident,
            (pair.source, pair.target),
            tolerance,
        );
        selected.push((pair.source, pair.target));
    }
    for (a, b) in selected {
        for &left in &groups[a] {
            for &right in &groups[b] {
                locks.mark(points, left, right);
            }
        }
    }
    locks
}

fn snap_pair(
    points: &mut [Point],
    groups: &[Vec<Corner>],
    incident: &[Vec<(usize, usize)>],
    (a, b): (usize, usize),
    tolerance: f64,
) {
    let p = points[groups[a][0].v];
    let q = points[groups[b][0].v];
    if p == q {
        return;
    }
    let lambda = tolerance / (tolerance + tolerance);
    let new_point = std::array::from_fn(|i| p[i] + lambda * (q[i] - p[i]));
    for &corner in &groups[a] {
        if !collinear(points, incident, &corner, new_point) {
            points[corner.v] = new_point;
        }
    }
    for &corner in &groups[b] {
        if !collinear(points, incident, &corner, new_point) {
            points[corner.v] = new_point;
        }
    }
}

fn collinear(
    points: &[Point],
    incident: &[Vec<(usize, usize)>],
    corner: &Corner,
    new_point: Point,
) -> bool {
    incident[corner.v]
        .iter()
        .any(|&(u, w)| exact_collinear_f64(points[u], new_point, points[w]))
}

impl Locks {
    fn mark(&mut self, points: &[Point], a: Corner, b: Corner) {
        let at = points[a.v];
        let left = self.side(at, (points[a.prev], a.edge), (points[b.next], b.next_edge));
        let right = self.side(at, (points[a.next], a.next_edge), (points[b.prev], b.edge));
        if left && right {
            self.vertices.extend([a.v, b.v]);
        }
    }

    /// CGAL internal/Snapping/helper.h:99-127 applies the angular test
    /// only to rays pointing in the same direction.
    fn side(&mut self, at: Point, (p, a): (Point, usize), (q, b): (Point, usize)) -> bool {
        if p == q {
            self.edges.extend([a, b]);
            return true;
        }
        let (x, y) = (minus(p, at), minus(q, at));
        let sp = dot(x, y);
        if sp < 0. || sp * sp < dot(x, x) * dot(y, y) * 0.999_992_283_970_463_1 {
            return false;
        }
        let nearer = exact_compare_distance(at, p, q) < 0;
        self.edges.insert(if nearer { a } else { b });
        true
    }
}
