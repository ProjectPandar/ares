//! Incremental constrained Delaunay triangulation for MeshRepair.
//! Point insertion, face slots and constraint insertion follow CGAL's
//! triangulation data structure (`cdt/insert.rs`, `cdt/constraint.rs`).

use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::Range;

use super::Face;

mod constraint;
mod insert;
mod legalize;
mod plane;

pub(super) use plane::{Plane, Projected};

type Edge = (usize, usize);
type FaceEdge = (usize, usize);
const INF: usize = usize::MAX;
const CW: [usize; 3] = [2, 0, 1];
const CCW: [usize; 3] = [1, 2, 0];

fn sides([a, b, c]: Face) -> [Edge; 3] {
    [(b, c), (c, a), (a, b)]
}

fn key((a, b): Edge) -> Edge {
    (a.min(b), a.max(b))
}

struct Cdt<'a, P: ?Sized> {
    points: &'a P,
    faces: Vec<Option<Face>>,
    free: Vec<usize>,
    left: HashMap<Edge, FaceEdge>,
    fixed: HashSet<Edge>,
    vface: Vec<Option<usize>>,
}

/// Each loop's points precede its constraints (MeshRepair.cpp:705-719).
/// For a single simple loop, odd nesting is precisely the complement
/// of the unconstrained flood from infinity used by triangulate_hole.
pub(super) fn triangulate<P: Plane + ?Sized>(
    points: &P,
    rings: &[Range<usize>],
) -> Option<Vec<Face>> {
    let mut mesh = Cdt {
        points,
        faces: Vec::new(),
        free: Vec::new(),
        left: HashMap::new(),
        fixed: HashSet::new(),
        vface: vec![None; points.len() + 1],
    };
    let start = rings
        .first()?
        .clone()
        .find(|&v| points.orient(0, 1, v) != 0)?;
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

impl<P: Plane + ?Sized> Cdt<'_, P> {
    fn face(&self, slot: usize) -> Face {
        self.faces[slot].expect("live triangulation face")
    }

    fn alloc(&mut self) -> usize {
        self.free.pop().unwrap_or_else(|| {
            self.faces.push(None);
            self.faces.len() - 1
        })
    }

    fn clear_left(&mut self, slot: usize, face: Face) {
        for (i, edge) in sides(face).into_iter().enumerate() {
            if self.left.get(&edge) == Some(&(slot, i)) {
                self.left.remove(&edge);
            }
        }
    }

    fn write(&mut self, slot: usize, face: Face) {
        if let Some(old) = self.faces[slot] {
            self.clear_left(slot, old);
        }
        self.faces[slot] = Some(face);
        for (i, edge) in sides(face).into_iter().enumerate() {
            self.left.insert(edge, (slot, i));
        }
    }

    fn create(&mut self, face: Face) -> usize {
        let slot = self.alloc();
        self.write(slot, face);
        slot
    }

    fn delete(&mut self, slot: usize) {
        let face = self.faces[slot].take().expect("delete live face");
        for (i, edge) in sides(face).into_iter().enumerate() {
            if self.left.get(&edge) == Some(&(slot, i)) {
                self.left.remove(&edge);
            }
        }
        self.free.push(slot);
    }

    fn neighbor(&self, slot: usize, i: usize) -> Option<FaceEdge> {
        let (a, b) = sides(self.face(slot))[i];
        self.left.get(&(b, a)).copied()
    }

    fn vid(&self, v: usize) -> usize {
        if v == INF { self.points.len() } else { v }
    }

    fn set_vface(&mut self, v: usize, slot: usize) {
        let index = self.vid(v);
        self.vface[index] = Some(slot);
    }

    fn vface_of(&self, v: usize) -> Option<usize> {
        let index = self.vid(v);
        self.vface[index]
    }

    fn interior(self) -> Option<Vec<Face>> {
        let mut inside = vec![None; self.faces.len()];
        let start = (0..self.faces.len())
            .find(|&slot| self.faces[slot].is_some_and(|f| f.contains(&INF)))?;
        let mut queue = VecDeque::from([(start, false)]);
        while let Some((slot, odd)) = queue.pop_front() {
            if let Some(value) = inside[slot] {
                (value == odd).then_some(())?;
                continue;
            }
            inside[slot] = Some(odd);
            let face = self.faces[slot]?;
            for edge in sides(face) {
                let (a, b) = edge;
                let neighbor = self.left[&(b, a)].0;
                queue.push_back((neighbor, odd ^ self.fixed.contains(&key(edge))));
            }
        }
        Some(
            self.faces
                .into_iter()
                .zip(inside)
                .filter_map(|(face, marked)| {
                    let face = face?;
                    (marked == Some(true) && !face.contains(&INF)).then_some(face)
                })
                .collect(),
        )
    }
}
