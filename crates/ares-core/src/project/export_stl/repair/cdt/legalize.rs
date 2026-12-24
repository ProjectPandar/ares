//! Delaunay legalization after constraint retriangulation
//! (`Constrained_Delaunay_triangulation_2.h:54-86,619-705,977-988`).

use std::cmp::Ordering;
use std::collections::VecDeque;

use super::{CCW, CW, Cdt, FaceEdge, Plane, sides};

impl<P: Plane + ?Sized> Cdt<'_, P> {
    fn compare_edges(&self, a: FaceEdge, b: FaceEdge) -> Ordering {
        let ends = |edge: FaceEdge| sides(self.face(edge.0))[edge.1];
        let (a, b) = (ends(a), ends(b));
        let compare = |i, j| self.points.compare_xy(i, j);
        compare(a.0, b.0).then_with(|| compare(a.1, b.1))
    }

    fn mirror_edge(&self, edge: FaceEdge) -> FaceEdge {
        self.neighbor(edge.0, edge.1)
            .expect("triangulation edge has a neighbor")
    }

    /// The smaller of both halfedges, and its place in the ordered set.
    fn slot(&self, set: &VecDeque<FaceEdge>, edge: FaceEdge) -> (FaceEdge, Result<usize, usize>) {
        let mirror = self.mirror_edge(edge);
        let chosen = if self.compare_edges(edge, mirror).is_lt() {
            edge
        } else {
            mirror
        };
        let place = set.binary_search_by(|&other| self.compare_edges(other, chosen));
        (chosen, place)
    }

    fn insert_if_flipable(&self, set: &mut VecDeque<FaceEdge>, edge: FaceEdge) {
        if !self.is_flipable(edge.0, edge.1) {
            return;
        }
        if let (chosen, Err(place)) = self.slot(set, edge) {
            set.insert(place, chosen);
        }
    }

    /// Semantics of `Constrained_Delaunay_triangulation_2::propagating_flip`
    /// on the edges created by one constraint retriangulation.
    pub(super) fn propagating_flip_edges(&mut self, new_edges: &[FaceEdge]) {
        let mut set = VecDeque::new();
        for &edge in new_edges {
            self.insert_if_flipable(&mut set, edge);
        }
        while let Some((face, side)) = set.pop_front() {
            let (neighbor, mirror) = self
                .neighbor(face, side)
                .expect("flipped edge has a neighbor");
            let wings = [
                (face, CW[side]),
                (face, CCW[side]),
                (neighbor, CW[mirror]),
                (neighbor, CCW[mirror]),
            ];
            for edge in wings {
                let (_, found) = self.slot(&set, edge);
                found.ok().and_then(|place| set.remove(place));
            }
            let diagonal = sides(self.face(face))[side];
            let _ = self.flip(diagonal);
            let next = [
                (face, side),
                (face, CW[side]),
                (neighbor, mirror),
                (neighbor, CW[mirror]),
            ];
            for edge in next {
                self.insert_if_flipable(&mut set, edge);
            }
        }
    }
}
