//! CGAL `Euler_operations.h` connectivity primitives used by the
//! degenerate strip collapse, mirroring `Surface_mesh` semantics.

use super::mesh::Mesh;

impl Mesh {
    fn insert_halfedge(&mut self, h: usize, f: usize) {
        let next = self.next(f);
        self.set_next(h, next);
        self.set_next(f, h);
        let face = self.face(f);
        self.set_face(h, face);
    }

    fn insert_tip(&mut self, h: usize, h2: usize) {
        let next = self.next(h2);
        self.set_next(h, next);
        self.set_next(h2, self.opposite(h));
        let target = self.target(h2);
        self.set_target(h, target);
    }

    fn split_vertex(&mut self, h1: usize, h2: usize) -> usize {
        let hnew = self.add_edge();
        let hnewopp = self.opposite(hnew);
        let vnew = self.add_vertex();
        self.insert_halfedge(hnew, h2);
        self.insert_halfedge(hnewopp, h1);
        let target = self.target(h1);
        self.set_target(hnew, target);
        let end = hnewopp;
        let mut cur = hnewopp;
        loop {
            self.set_target(cur, vnew);
            cur = self.opposite(self.next(cur));
            if cur == end {
                break;
            }
        }
        self.set_vertex_halfedge_of(hnew);
        self.set_vertex_halfedge_of(end);
        hnew
    }

    pub(super) fn split_edge(&mut self, h: usize) -> usize {
        let h1 = self.prev(h);
        let h2 = self.opposite(h);
        let s = self.split_vertex(h1, h2);
        self.opposite(s)
    }

    pub(super) fn split_face(&mut self, h1: usize, h2: usize) -> usize {
        let hnew = self.add_edge();
        let fnew = self.add_face();
        self.insert_tip(hnew, h2);
        let ohnew = self.opposite(hnew);
        self.insert_tip(ohnew, h1);
        let face = self.face(h1);
        self.set_face(hnew, face);
        let mut cur = ohnew;
        loop {
            self.set_face(cur, fnew);
            cur = self.next(cur);
            if cur == ohnew {
                break;
            }
        }
        let fh = self.face(hnew);
        let origin = self.origins[fh];
        self.origins[fnew] = origin;
        self.set_face_anchor(fh, hnew);
        let foh = self.face(ohnew);
        self.set_face_anchor(foh, ohnew);
        hnew
    }

    pub(super) fn flip_edge(&mut self, h: usize) {
        let s = self.source(h);
        let t = self.target(h);
        let nh = self.next(h);
        let nnh = self.next(nh);
        let oh = self.opposite(h);
        let noh = self.next(oh);
        let nnoh = self.next(noh);
        let s2 = self.target(nh);
        let t2 = self.target(noh);
        let fh = self.face(h);
        let foh = self.face(oh);
        if self.vertex_halfedge[s] == oh {
            self.set_vertex_halfedge_for(s, nnh);
        }
        if self.vertex_halfedge[t] == h {
            self.set_vertex_halfedge_for(t, nnoh);
        }
        self.set_next(h, nnoh);
        self.set_next(oh, nnh);
        self.set_target(h, t2);
        self.set_target(oh, s2);
        self.set_next(nh, h);
        self.set_next(noh, oh);
        self.set_next(nnoh, nh);
        self.set_next(nnh, noh);
        self.set_face(nnoh, fh);
        self.set_face(nnh, foh);
        self.set_face_anchor(fh, h);
        self.set_face_anchor(foh, oh);
    }
}
