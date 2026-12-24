//! Single-mesh vertex-to-edge pass (CGAL internal/Snapping/snap.h).

use std::collections::BTreeMap;

use super::super::surface::{Border, add_vertex};
use super::{Cycle, Edge, Face, Point, Surface, cross, distance_squared, dot, minus, snap::Locks};

struct Source {
    vertex: usize,
    direction: Point,
    best: Option<Candidate>,
}

struct Candidate {
    edge: usize,
    position: Point,
    squared: f64,
    alignment: f64,
}

impl Candidate {
    // snap.h:332-349 prefers parallel edges at comparable distances.
    fn beats(&self, old: &Self) -> bool {
        4.0 * self.squared < old.squared
            || (4.0 * old.squared >= self.squared && self.alignment > old.alignment)
    }
}

fn direction(a: Point, b: Point) -> Point {
    let d = minus(b, a);
    let length = dot(d, d).sqrt();
    d.map(|x| x / length)
}

fn project(p: Point, a: Point, b: Point) -> Point {
    let d = minus(b, a);
    let t = dot(minus(p, a), d) / dot(d, d);
    if t <= 0.0 {
        a
    } else if t >= 1.0 {
        b
    } else {
        std::array::from_fn(|i| a[i] + t * d[i])
    }
}

fn sources(points: &[Point], cycles: &[Cycle], locks: &Locks) -> Vec<Source> {
    let mut sources = Vec::new();
    for cycle in cycles {
        for (i, edge) in cycle.iter().enumerate() {
            let next = cycle[(i + 1) % cycle.len()].to;
            if !locks.vertices.contains(&edge.to) && points[edge.from] != points[next] {
                sources.push(Source {
                    vertex: edge.to,
                    direction: direction(points[edge.from], points[edge.to]),
                    best: None,
                });
            }
        }
    }
    sources
}

pub(super) struct Split {
    edge: Edge,
    vertices: Vec<(usize, Point)>,
}

/// Query a sorted range along the widest axis, then test each candidate
/// against the other two bounds and the segment itself (:387-467,598-613).
pub(super) fn projections(
    points: &[Point],
    cycles: &[Cycle],
    locks: &Locks,
    tolerance: f64,
) -> Vec<Split> {
    let mut queries = sources(points, cycles, locks);
    let edges: Vec<_> = cycles
        .iter()
        .flatten()
        .filter(|e| !locks.edges.contains(&e.id))
        .collect();
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for query in &queries {
        for (i, x) in points[query.vertex].into_iter().enumerate() {
            lo[i] = lo[i].min(x);
            hi[i] = hi[i].max(x);
        }
    }
    let span = minus(hi, lo);
    let axis = (1..3).fold(0usize, |best, index| {
        if span[index] > span[best] {
            index
        } else {
            best
        }
    });
    let coord = |s: &Source| points[s.vertex][axis];
    queries.sort_by(|s, t| coord(s).total_cmp(&coord(t)));
    for (index, edge) in edges.iter().enumerate() {
        let (a, b) = (points[edge.from], points[edge.to]);
        let start = queries.partition_point(|s| coord(s) < a[axis].min(b[axis]) - tolerance);
        let end = queries.partition_point(|s| coord(s) <= a[axis].max(b[axis]) + tolerance);
        let unit = direction(a, b);
        for s in &mut queries[start..end] {
            let p = points[s.vertex];
            if p == a
                || p == b
                || (0..3)
                    .any(|i| p[i] < a[i].min(b[i]) - tolerance || p[i] > a[i].max(b[i]) + tolerance)
            {
                continue;
            }
            let position = project(p, a, b);
            let next = Candidate {
                edge: index,
                position,
                squared: distance_squared(p, position),
                alignment: dot(unit, s.direction).abs(),
            };
            if next.squared <= tolerance * tolerance
                && s.best.as_ref().is_none_or(|old| next.beats(old))
            {
                s.best = Some(next);
            }
        }
    }
    // split_edges walks a map ordered by halfedge (:1136).
    let mut splits = BTreeMap::new();
    for s in queries {
        if let Some(c) = s.best {
            let split = splits.entry(edges[c.edge].id).or_insert_with(|| Split {
                edge: *edges[c.edge],
                vertices: Vec::new(),
            });
            split.vertices.push((s.vertex, c.position));
        }
    }
    splits.into_values().collect()
}

/// Check both diagonals of the new quadrilateral (:811-848).
fn diagonal([p, a, c, b]: [Point; 4]) -> Option<bool> {
    let ab = dot(
        cross(minus(c, a), minus(b, c)),
        cross(minus(p, b), minus(a, p)),
    );
    let pc = dot(
        cross(minus(a, p), minus(a, c)),
        cross(minus(b, c), minus(b, p)),
    );
    (pc.max(ab) > 0.).then_some(pc > ab)
}

fn valid_move(points: &[Point], faces: &[Face], incident: &[usize], v: usize, p: Point) -> bool {
    incident.iter().all(|&i| {
        let f = faces[i];
        let Some(k) = f.iter().position(|&x| x == v) else {
            return true;
        };
        let a = points[f[(k + 1) % 3]];
        let b = points[f[(k + 2) % 3]];
        let normal = |q| cross(minus(a, q), minus(b, q));
        dot(normal(points[v]), normal(p)) > 0.0
    })
}

/// After splitting, the original halfedge starts at the new point.
/// The added triangle inherits the source face's paint group (:898-930).
pub(super) fn split(
    points: &mut Vec<Point>,
    surface: &mut Surface,
    provenance: &mut Vec<Vec<usize>>,
    splits: Vec<Split>,
) {
    if splits.is_empty() {
        return;
    }
    let mut incident = vec![Vec::new(); points.len()];
    for (i, f) in surface.faces.iter().enumerate() {
        for &v in f {
            incident[v].push(i);
        }
    }
    for mut split in splits {
        let Edge {
            id, mut from, to, ..
        } = split.edge;
        let distance = |p| distance_squared(points[from], p);
        split
            .vertices
            .sort_by(|a, b| distance(a.1).total_cmp(&distance(b.1)));
        for (v, projection) in split.vertices {
            // The face runs to, from, c.
            let (face, k) = surface.corner(id);
            let c = surface.faces[face][(k + 2) % 3];
            let [_, from_c, c_to]: [usize; 3] =
                std::array::from_fn(|i| surface.edges[face][(k + i) % 3]);
            let (a, b) = (points[from], points[to]);
            let p = project(projection, a, b);
            if v == c || p == a || p == b || !valid_move(points, &surface.faces, &incident[v], v, p)
            {
                continue;
            }
            let Some(first) = diagonal([p, a, points[c], b]) else {
                continue;
            };
            points[v] = p;
            let added = add_vertex(points, &mut surface.free_vertices, p);
            let split_off = surface.add_edge();
            let diagonal = surface.add_edge();
            let extra_index = surface.faces.len();
            let (kept, kept_edges, extra, extra_edges) = if first {
                (
                    [c, to, added],
                    [c_to, id, diagonal],
                    [added, from, c],
                    [split_off, from_c, diagonal],
                )
            } else {
                (
                    [to, added, from],
                    [id, split_off, diagonal],
                    [from, c, to],
                    [from_c, c_to, diagonal],
                )
            };
            surface.faces[face] = kept;
            surface.edges[face] = kept_edges;
            surface.faces.push(extra);
            surface.edges.push(extra_edges);
            let prev = surface.borders[&id].prev;
            let border = Border {
                face,
                next: id,
                prev,
            };
            surface.borders.insert(split_off, border);
            surface.link(prev, split_off);
            surface.link(split_off, id);
            for edge in extra_edges {
                let border = surface.borders.get_mut(&edge);
                border.into_iter().for_each(|b| b.face = extra_index);
            }
            incident.resize_with(points.len(), Vec::new);
            incident[added].push(face);
            for i in extra {
                incident[i].push(extra_index);
            }
            provenance.push(provenance[face].clone());
            from = added;
        }
    }
}
