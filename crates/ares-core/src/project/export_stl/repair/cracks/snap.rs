//! CGAL internal/Snapping/snap_vertices.h:762-1144, constant tolerances.

use std::collections::{HashMap, HashSet};

use super::super::weld_border::neighbors;
use super::{Cycle, Face, Point, cross, distance_squared, dot, key, minus};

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

fn groups(points: &[Point], cycles: &[Cycle]) -> Vec<Vec<Corner>> {
    let mut ids = HashMap::new();
    let mut groups: Vec<Vec<Corner>> = Vec::new();
    for cycle in cycles {
        for (i, edge) in cycle.iter().enumerate() {
            let v = edge.to;
            let index = *ids.entry(key(points[v])).or_insert_with(|| {
                groups.push(Vec::new());
                groups.len() - 1
            });
            let next = cycle[(i + 1) % cycle.len()];
            groups[index].push(Corner {
                prev: edge.from,
                v,
                next: next.to,
                edge: edge.id,
                next_edge: next.id,
            });
        }
    }
    groups
}

fn matches(points: &[Point], groups: &[Vec<Corner>], tolerance: f64) -> Vec<(usize, usize)> {
    let mut grid: HashMap<_, Vec<usize>> = HashMap::new();
    let mut pairs = Vec::new();
    for (i, group) in groups.iter().enumerate() {
        let p = points[group[0].v];
        let cell = p.map(|x| (x / tolerance).floor() as i64);
        for &j in neighbors(cell).filter_map(|c| grid.get(&c)).flatten() {
            let d = distance_squared(p, points[groups[j][0].v]);
            if d <= tolerance * tolerance {
                pairs.push((d, j, i));
            }
        }
        grid.entry(cell).or_default().push(i);
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut matched = vec![false; groups.len()];
    let mut accepted = Vec::new();
    for (_, a, b) in pairs {
        if !matched[a] && !matched[b] {
            matched[a] = true;
            matched[b] = true;
            accepted.push((a, b));
        }
    }
    accepted
}

pub(super) fn positions(
    points: &mut [Point],
    faces: &[Face],
    cycles: &[Cycle],
    tolerance: f64,
) -> Locks {
    let groups = groups(points, cycles);
    let pairs = matches(points, &groups, tolerance);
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
    for &(a, b) in &pairs {
        let p = points[groups[a][0].v];
        let q = points[groups[b][0].v];
        let midpoint = std::array::from_fn(|i| p[i] + (q[i] - p[i]) * 0.5);
        for corner in groups[a].iter().chain(&groups[b]) {
            let normal = |&(u, w): &(usize, usize)| {
                cross(minus(points[u], midpoint), minus(points[w], midpoint))
            };
            if incident[corner.v]
                .iter()
                .all(|pair| normal(pair) != [0.; 3])
            {
                points[corner.v] = midpoint;
            }
        }
    }
    for (a, b) in pairs {
        for &left in &groups[a] {
            for &right in &groups[b] {
                locks.mark(points, left, right);
            }
        }
    }
    locks
}

impl Locks {
    fn mark(&mut self, points: &[Point], a: Corner, b: Corner) {
        let left = self.side(points, a, b);
        let right = self.side(points, b, a);
        if left && right {
            self.vertices.extend([a.v, b.v]);
        }
    }

    /// CGAL internal/Snapping/helper.h:99-127 applies the angular test
    /// only to rays pointing in the same direction.
    fn side(&mut self, points: &[Point], a: Corner, b: Corner) -> bool {
        if points[a.prev] == points[b.next] {
            self.edges.extend([a.edge, b.next_edge]);
            return true;
        }
        let x = minus(points[a.prev], points[a.v]);
        let y = minus(points[b.next], points[a.v]);
        let sp = dot(x, y);
        let (xx, yy) = (dot(x, x), dot(y, y));
        if sp < 0. || sp * sp < xx * yy * 0.999_992_283_970_463_1 {
            return false;
        }
        self.edges
            .insert(if xx < yy { a.edge } else { b.next_edge });
        true
    }
}
