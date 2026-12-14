//! Incremental constrained Delaunay triangulation for MeshRepair.
//! A directed edge owns the slot of the face on its left. A flip
//! replaces one vertex in each of two slots, preserving the order
//! in which the region filler enumerates finite faces.

use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::Range;

use super::Face;
use super::cdt2::{incircle_sign, orient_sign};

type Point = [f64; 2];
type Edge = (usize, usize);
const INF: usize = usize::MAX;

fn sides([a, b, c]: Face) -> [Edge; 3] {
    [(b, c), (c, a), (a, b)]
}

fn key((a, b): Edge) -> Edge {
    (a.min(b), a.max(b))
}

struct Cdt<'a> {
    points: &'a [Point],
    faces: Vec<Face>,
    left: HashMap<Edge, (usize, usize)>,
    fixed: HashSet<Edge>,
}

/// Each loop's points precede its constraints (MeshRepair.cpp:705-719).
/// For a single simple loop, odd nesting is precisely the complement
/// of the unconstrained flood from infinity used by triangulate_hole.
pub(super) fn triangulate(points: &[Point], rings: &[Range<usize>]) -> Option<Vec<Face>> {
    let mut mesh = Cdt {
        points,
        faces: Vec::new(),
        left: HashMap::new(),
        fixed: HashSet::new(),
    };
    let start = rings
        .first()?
        .clone()
        .find(|&v| orient_sign(points, 0, 1, v) != 0)?;
    mesh.seed(start);
    for ring in rings {
        for v in ring.clone() {
            if v != start && v > 1 {
                mesh.insert(v)?;
            }
        }
        for a in ring.clone() {
            let b = if a + 1 == ring.end { ring.start } else { a + 1 };
            mesh.constrain((a, b))?;
        }
    }
    mesh.interior()
}

impl Cdt<'_> {
    fn seed(&mut self, third: usize) {
        // The finite triangle and its three neighbors after the
        // dimension increase (Triangulation_data_structure_2.h:1026).
        let ccw = orient_sign(self.points, 0, 1, third) > 0;
        for mut face in [[1, INF, third], [0, 1, third], [INF, 0, third], [1, 0, INF]] {
            if !ccw {
                face.swap(0, 1);
            }
            self.put(self.faces.len(), face);
        }
    }

    fn put(&mut self, slot: usize, face: Face) {
        if slot == self.faces.len() {
            self.faces.push(face);
        } else {
            self.faces[slot] = face;
        }
        for (i, edge) in sides(face).into_iter().enumerate() {
            self.left.insert(edge, (slot, i));
        }
    }

    /// Split a face as in Triangulation_data_structure_2.h:953-981.
    /// Splitting an edge is a face insertion followed by one flip.
    fn split(&mut self, slot: usize, v: usize) {
        let [a, b, c] = self.faces[slot];
        self.put(slot, [v, b, c]);
        self.put(self.faces.len(), [a, v, c]);
        self.put(self.faces.len(), [a, b, v]);
    }

    fn opposite(&self, edge: Edge) -> usize {
        let (slot, i) = self.left[&edge];
        self.faces[slot][i]
    }

    fn flip(&mut self, (a, b): Edge) -> Edge {
        let (f, i) = self.left.remove(&(a, b)).unwrap();
        let (g, j) = self.left.remove(&(b, a)).unwrap();
        let (mut left, mut right) = (self.faces[f], self.faces[g]);
        let (c, d) = (left[i], right[j]);
        left[(i + 2) % 3] = d;
        right[(j + 2) % 3] = c;
        self.put(f, left);
        self.put(g, right);
        (c, d)
    }

    fn insert(&mut self, v: usize) -> Option<()> {
        let mut visible = Vec::new();
        for (slot, &face) in self.faces.iter().enumerate() {
            let edges = sides(face);
            if let Some(i) = face.iter().position(|&x| x == INF) {
                let (a, b) = edges[i];
                visible.extend((orient_sign(self.points, a, b, v) > 0).then_some((a, b)));
                continue;
            }
            let signs = edges.map(|(a, b)| orient_sign(self.points, a, b, v));
            if !signs.contains(&-1) {
                return self.insert_inside(slot, v, signs);
            }
        }
        // A point outside the hull sees one contiguous chain. Split
        // one infinite face, then flip the spokes to infinity along it.
        let &(a, b) = visible.first()?;
        self.split(self.left[&(a, b)].0, v);
        let (mut first, mut last) = (a, b);
        for _ in 1..visible.len() {
            if let Some(&(x, _)) = visible.iter().find(|&&(_, y)| y == first) {
                self.flip((first, INF));
                first = x;
            } else {
                let &(_, y) = visible.iter().find(|&&(x, _)| x == last)?;
                self.flip((last, INF));
                last = y;
            }
        }
        self.legalize(visible);
        Some(())
    }

    fn insert_inside(&mut self, slot: usize, v: usize, signs: [i32; 3]) -> Option<()> {
        let edges = sides(self.faces[slot]);
        let mut zeros = signs.iter().enumerate().filter(|&(_, &s)| s == 0);
        if let Some((i, _)) = zeros.next() {
            let (a, b) = edges[i];
            if zeros.next().is_some() || self.fixed.contains(&key((a, b))) {
                return None;
            }
            let d = self.opposite((b, a));
            self.split(slot, v);
            self.flip((a, b));
            self.legalize(edges.into_iter().chain([(a, d), (d, b)]));
        } else {
            self.split(slot, v);
            self.legalize(edges);
        }
        Some(())
    }

    fn legalize(&mut self, edges: impl IntoIterator<Item = Edge>) {
        let mut queue: Vec<_> = edges.into_iter().collect();
        while let Some((a, b)) = queue.pop() {
            if self.fixed.contains(&key((a, b))) || !self.left.contains_key(&(a, b)) {
                continue;
            }
            let c = self.opposite((a, b));
            let d = self.opposite((b, a));
            if [a, b, c, d].contains(&INF) {
                continue;
            }
            let sign = incircle_sign(self.points, a, b, c, d);
            if sign > 0 || (sign == 0 && self.perturb(a, b, c, d)) {
                self.flip((a, b));
                queue.extend([(a, c), (c, b), (b, d), (d, a)]);
            }
        }
    }

    // Triangulation_2.h:3604-3628. On a circle the largest point's
    // coefficient is positive exactly when it lies on the old diagonal.
    fn perturb(&self, a: usize, b: usize, c: usize, d: usize) -> bool {
        let points = self.points;
        let greater = |i, j| if points[i] > points[j] { i } else { j };
        points[greater(a, b)] > points[greater(c, d)]
    }

    fn crosses(&self, (a, b): Edge, (c, d): Edge) -> bool {
        let sign = |i, j, k| orient_sign(self.points, i, j, k);
        sign(a, b, c) * sign(a, b, d) < 0 && sign(c, d, a) * sign(c, d, b) < 0
    }

    fn constrain(&mut self, edge: Edge) -> Option<()> {
        if self.left.contains_key(&edge) {
            self.fixed.insert(key(edge));
            return Some(());
        }
        let mut crossed: VecDeque<_> = self
            .faces
            .iter()
            .copied()
            .flat_map(sides)
            .filter(|&(a, b)| a < b && b != INF && self.crosses(edge, (a, b)))
            .collect();
        let mut changed = Vec::new();
        let mut blocked = 0;
        while let Some((a, b)) = crossed.pop_front() {
            if self.fixed.contains(&key((a, b))) {
                return None;
            }
            let across = (self.opposite((a, b)), self.opposite((b, a)));
            if self.crosses((a, b), across) && !self.crosses(edge, across) {
                blocked = 0;
                changed.push(self.flip((a, b)));
                continue;
            }
            crossed.push_back((a, b));
            blocked += 1;
            if blocked == crossed.len() {
                return None;
            }
        }
        self.left.get(&edge)?;
        self.fixed.insert(key(edge));
        self.legalize(changed);
        Some(())
    }

    fn interior(self) -> Option<Vec<Face>> {
        let mut inside = vec![None; self.faces.len()];
        let start = self.faces.iter().position(|f| f.contains(&INF))?;
        let mut queue = VecDeque::from([(start, false)]);
        while let Some((slot, odd)) = queue.pop_front() {
            if let Some(value) = inside[slot] {
                (value == odd).then_some(())?;
                continue;
            }
            inside[slot] = Some(odd);
            for (a, b) in sides(self.faces[slot]) {
                queue.push_back((
                    self.left[&(b, a)].0,
                    odd ^ self.fixed.contains(&key((a, b))),
                ));
            }
        }
        Some(
            self.faces
                .into_iter()
                .zip(inside)
                .filter_map(|(face, marked)| (marked == Some(true)).then_some(face))
                .collect(),
        )
    }
}
