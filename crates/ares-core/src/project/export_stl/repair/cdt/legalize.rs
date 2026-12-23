//! Delaunay legalization after constraint retriangulation
//! (`Constrained_Delaunay_triangulation_2.h:54-86,619-705,977-988`).

use std::cmp::Ordering;
use std::collections::BTreeSet;

use super::{CCW, CW, Cdt, FaceEdge, Point, sides};

#[derive(Clone, Copy)]
struct OrderedEdge {
    edge: FaceEdge,
    first: Point,
    second: Point,
}

fn compare_xy(a: Point, b: Point) -> Ordering {
    a[0].partial_cmp(&b[0])
        .expect("finite point")
        .then(a[1].partial_cmp(&b[1]).expect("finite point"))
}

impl PartialEq for OrderedEdge {
    fn eq(&self, other: &Self) -> bool {
        compare_xy(self.first, other.first) == Ordering::Equal
            && compare_xy(self.second, other.second) == Ordering::Equal
    }
}

impl Eq for OrderedEdge {}

impl PartialOrd for OrderedEdge {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for OrderedEdge {
    fn cmp(&self, other: &Self) -> Ordering {
        compare_xy(self.first, other.first).then(compare_xy(self.second, other.second))
    }
}

impl Cdt<'_> {
    fn ordered(&self, edge: FaceEdge) -> OrderedEdge {
        let (first, second) = sides(self.face(edge.0))[edge.1];
        OrderedEdge {
            edge,
            first: self.points[first],
            second: self.points[second],
        }
    }

    fn less_edge(&self, a: FaceEdge, b: FaceEdge) -> bool {
        self.ordered(a) < self.ordered(b)
    }

    fn mirror_edge(&self, edge: FaceEdge) -> FaceEdge {
        self.neighbor(edge.0, edge.1)
            .expect("triangulation edge has a neighbor")
    }

    fn erase_chosen(&self, set: &mut BTreeSet<OrderedEdge>, edge: FaceEdge) {
        let mirror = self.mirror_edge(edge);
        let chosen = if self.less_edge(edge, mirror) {
            edge
        } else {
            mirror
        };
        set.remove(&self.ordered(chosen));
    }

    fn insert_if_flipable(&self, set: &mut BTreeSet<OrderedEdge>, edge: FaceEdge) {
        if !self.is_flipable(edge.0, edge.1) {
            return;
        }
        let mirror = self.mirror_edge(edge);
        let chosen = if self.less_edge(edge, mirror) {
            edge
        } else {
            mirror
        };
        set.insert(self.ordered(chosen));
    }

    /// Semantics of `Constrained_Delaunay_triangulation_2::propagating_flip`
    /// on the edges created by one constraint retriangulation.
    pub(super) fn propagating_flip_edges(&mut self, new_edges: &[FaceEdge]) {
        let mut set = BTreeSet::new();
        for &edge in new_edges {
            self.insert_if_flipable(&mut set, edge);
        }
        while let Some(min) = set.pop_first() {
            let (face, side) = min.edge;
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
                self.erase_chosen(&mut set, edge);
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
