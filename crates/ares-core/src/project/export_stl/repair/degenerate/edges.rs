//! `PMP::remove_degenerate_edges` (`repair_degeneracies.h:1458-1955`):
//! collapse the edges of length 0.

use std::collections::{BTreeMap, BTreeSet};

use super::Mesh;

mod border;
mod star;

/// A CGAL edge descriptor keeps the halfedge it was made from, while the
/// order of a set only looks at the edge.
pub(super) type EdgeSet = BTreeMap<usize, usize>;

pub(super) fn is_null(mesh: &Mesh, h: usize) -> bool {
    mesh.point(mesh.source(h)) == mesh.point(mesh.target(h))
}

/// The sets that lose an edge or a face when the mesh does.
struct Work<'a> {
    range: EdgeSet,
    null: EdgeSet,
    faces: &'a mut BTreeSet<usize>,
}

impl Work<'_> {
    fn forget(&mut self, h: usize) {
        self.range.remove(&(h >> 1));
        self.null.remove(&(h >> 1));
    }

    fn add(&mut self, h: usize) {
        self.range.entry(h >> 1).or_insert(h);
        self.null.entry(h >> 1).or_insert(h);
    }

    fn collapse(&mut self, mesh: &mut Mesh, h: usize) {
        self.forget(h);
        for side in [h, h ^ 1] {
            if !mesh.is_border(side) {
                self.forget(mesh.prev(side));
                self.faces.remove(&mesh.face(side));
            }
        }
        mesh.collapse_edge(h);
    }

    /// An edge that fails the link condition. `false` when it has to stay.
    fn resolve(&mut self, mesh: &mut Mesh, h: usize) -> bool {
        if let Some(border) = [h, h ^ 1].into_iter().find(|&h| mesh.is_border(h)) {
            return !mesh.is_triangle(border) && border::remove(self, mesh, border ^ 1);
        }
        let on_border = |h| mesh.around_target(h).iter().any(|&h| mesh.is_border(h));
        !(on_border(h) && on_border(h ^ 1)) && star::replace(self, mesh, h)
    }
}

/// Returns `false` when an edge of length 0 is left.
pub(super) fn remove(mesh: &mut Mesh, range: EdgeSet, faces: &mut BTreeSet<usize>) -> bool {
    let mut work = Work {
        range,
        null: EdgeSet::new(),
        faces,
    };
    loop {
        let null = work.range.iter().filter(|&(_, &h)| is_null(mesh, h));
        work.null = null.map(|(&e, &h)| (e, h)).collect();
        let mut from = 0;
        while let Some((&e, &h)) = work.null.range(from..).next() {
            from = e + 1;
            if mesh.satisfies_link_condition(h) {
                work.collapse(mesh, h);
                from = 0;
            }
        }
        let (mut some_removed, mut all_removed) = (false, true);
        while let Some((e, h)) = work.null.pop_first() {
            work.range.remove(&e);
            let removed = if mesh.satisfies_link_condition(h) {
                work.collapse(mesh, h);
                true
            } else {
                work.resolve(mesh, h)
            };
            some_removed |= removed;
            all_removed &= removed;
        }
        if all_removed || !some_removed {
            return all_removed;
        }
    }
}
