use super::{Mesh, NULL};

impl Mesh {
    /// `Euler::does_satisfy_link_condition` (`Euler_operations.h:1460-1554`).
    pub(crate) fn satisfies_link_condition(&self, h: usize) -> bool {
        let opp = h ^ 1;
        let end = self.target(h);
        let (left, right) = (self.target(self.next(h)), self.target(self.next(opp)));
        let (h_border, opp_border) = (self.is_border(h), self.is_border(opp));
        for out in self.around_target(opp).into_iter().map(|h| h ^ 1) {
            let k = self.target(out);
            if out != h
                && self.around_vertex(k).iter().any(|&h| self.source(h) == end)
                && !((left == k && !h_border) || (right == k && !opp_border))
            {
                return false;
            }
        }
        // An isolated triangle, or one that hangs on a non-manifold vertex.
        let hangs = |h: usize| self.is_border(self.next(h) ^ 1) && self.is_border(self.prev(h) ^ 1);
        if (!h_border && hangs(h)) || (!opp_border && hangs(opp)) {
            return false;
        }
        if h_border || opp_border {
            return true;
        }
        let both_on_border = self.is_border_vertex(self.source(h)) && self.is_border_vertex(end);
        let folded = self.next(h) == self.prev(opp) ^ 1 && self.prev(h) == self.next(opp) ^ 1;
        !both_on_border && !self.is_tetrahedron(h) && !folded
    }

    /// `is_tetrahedron` (`helpers.h:753-793`).
    fn is_tetrahedron(&self, h1: usize) -> bool {
        let (h2, h3) = (self.next(h1), self.prev(h1));
        let [h4, h5, h6] = [h1, h2, h3].map(|h| self.next(h ^ 1));
        let corner =
            |inner: usize, back: usize| inner != back ^ 1 && self.next(inner ^ 1) == back ^ 1;
        corner(h4, h3)
            && corner(h5, h1)
            && corner(h6, h2)
            && self.next(h4) ^ 1 == h5
            && self.next(h5) ^ 1 == h6
            && self.next(h6) ^ 1 == h4
            && [h1, h4, h5, h6]
                .into_iter()
                .all(|h| self.is_triangle(h) && !self.is_border(h))
    }

    /// `is_triangle` (`helpers.h`): the loop of `h` has three sides.
    pub(crate) fn is_triangle(&self, h: usize) -> bool {
        self.next(self.next(self.next(h))) == h
    }

    /// `Euler::collapse_edge` (`Euler_operations.h:1578-1676`) for triangles.
    /// The source of `pq` goes, its target stays.
    pub(crate) fn collapse_edge(&mut self, pq: usize) {
        let qp = pq ^ 1;
        let (pt, qb) = (self.prev(pq) ^ 1, self.prev(qp) ^ 1);
        let (top, bottom) = (!self.is_border(pq), !self.is_border(qp));
        let (top_left, bottom_right) = (!self.is_border(pt), !self.is_border(qb));
        let mut erased = false;
        if top {
            if top_left {
                self.join_face(pt);
            } else {
                self.remove_face(pt ^ 1);
                erased = !bottom;
            }
        }
        if bottom && bottom_right {
            self.join_face(qb);
        } else if bottom {
            if !top {
                erased = true;
                self.swap_vertices(self.source(pq), self.target(pq));
            }
            self.remove_face(qb ^ 1);
        }
        if !erased {
            self.join_vertex(pq);
        }
    }

    /// `Euler::join_face` (`Euler_operations.h:38-79`).
    fn join_face(&mut self, h: usize) {
        let opp = h ^ 1;
        let (hprev, gprev) = (self.prev(h), self.prev(opp));
        let (f, joined) = (self.face(h), self.face(opp));
        self.remove_tip(hprev);
        self.remove_tip(gprev);
        if joined != NULL {
            self.remove_face_slot(joined);
        }
        let mut cur = hprev;
        while cur != gprev {
            cur = self.next(cur);
            self.set_face(cur, f);
        }
        if f != NULL {
            self.set_face_anchor(f, hprev);
        }
        self.set_vertex_halfedge_of_target(hprev);
        self.set_vertex_halfedge_of_target(gprev);
        self.remove_edge(h);
    }

    /// `Euler::join_vertex` (`Euler_operations.h:111-156`).
    fn join_vertex(&mut self, h: usize) {
        let opp = h ^ 1;
        let (hprev, gprev) = (self.prev(opp), self.prev(h));
        let (hnext, gnext) = (self.next(opp), self.next(h));
        let (removed, kept) = (self.target(opp), self.target(h));
        for incoming in self.around_target(opp) {
            self.set_target(incoming, kept);
        }
        self.set_next(hprev, hnext);
        self.set_next(gprev, gnext);
        self.set_vertex_halfedge_for(kept, gprev);
        for prev in [gprev, hprev] {
            if !self.is_border(prev) {
                self.set_face_anchor(self.face(prev), prev);
            }
        }
        self.remove_edge(h);
        self.remove_vertex(removed);
    }

    /// `internal::swap_vertices` (`helpers.h:841-857`).
    fn swap_vertices(&mut self, p: usize, q: usize) {
        let (hp, hq) = (self.vertex_halfedge(p), self.vertex_halfedge(q));
        let (around_p, around_q) = (self.around_target(hp), self.around_target(hq));
        for h in around_q {
            self.set_target(h, p);
        }
        for h in around_p {
            self.set_target(h, q);
        }
        self.set_vertex_halfedge_for(p, hq);
        self.set_vertex_halfedge_for(q, hp);
    }
}
