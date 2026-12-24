use std::collections::{HashMap, HashSet};

use super::Mesh;

impl Mesh {
    /// `extract_boundary_cycles`: the next border halfedge not yet seen
    /// starts a loop.
    pub(crate) fn boundary_cycles(&self) -> Vec<Vec<usize>> {
        let mut seen = HashSet::new();
        let mut cycles = Vec::new();
        for h in 0..2 * self.num_edges() {
            if !self.is_removed_edge(h) && self.is_border(h) && !seen.contains(&h) {
                let cycle = self.around_face(h);
                seen.extend(cycle.iter().copied());
                cycles.push(cycle);
            }
        }
        cycles
    }

    /// Close one border with traced faces (`Triangulate_hole_polygon_mesh.h:43-88`).
    /// Each face ends at the source of the halfedge it is stored with.
    pub(crate) fn fill_hole(&mut self, cycle: &[usize], faces: &[[usize; 3]]) {
        let (last, faces) = faces.split_last().expect("traced faces");
        let mut leaving: HashMap<_, _> = cycle.iter().map(|&h| (self.source(h), h)).collect();
        for &[i, j, _] in faces {
            let h = self.add_face_to_border(self.prev(leaving[&i]), leaving[&j]);
            leaving.insert(i, h ^ 1);
        }
        let h = leaving[&last[2]];
        let face = self.add_face_slot();
        for side in self.around_face(h) {
            self.set_face(side, face);
        }
        self.set_face_anchor(face, h);
    }

    /// `Euler::add_face_to_border` (`Euler_operations.h:1412-1453`).
    fn add_face_to_border(&mut self, h1: usize, h2: usize) -> usize {
        let face = self.add_face_slot();
        let h = self.add_edge_between(self.target(h2), self.target(h1));
        self.set_next(h ^ 1, self.next(h2));
        self.set_next(h2, h);
        self.set_next(h, self.next(h1));
        self.set_next(h1, h ^ 1);
        self.set_vertex_halfedge_of_target(h ^ 1);
        self.set_border(h ^ 1);
        for side in self.around_face(h) {
            self.set_face(side, face);
        }
        self.set_face_anchor(face, h);
        h
    }
}
