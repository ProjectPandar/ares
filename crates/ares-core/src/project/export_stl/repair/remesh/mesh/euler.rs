use super::{Mesh, NULL};

impl Mesh {
    /// `Euler_operations.h:739-930`.
    pub(crate) fn add_face(&mut self, face: &[usize]) -> usize {
        let n = face.len();
        let mut sorted = face.to_vec();
        sorted.sort_unstable();
        if sorted.windows(2).any(|pair| pair[0] == pair[1]) || n <= 2 {
            return NULL;
        }
        let mut halfedges = vec![NULL; n];
        let mut is_new = vec![false; n];
        if !self.prepare_face_edges(face, &mut halfedges, &mut is_new) {
            return NULL;
        }
        let mut next_cache: Vec<(usize, usize)> = Vec::with_capacity(3 * n);
        if !self.relink_face_patches(&halfedges, &is_new, &mut next_cache) {
            return NULL;
        }
        for i in 0..n {
            if is_new[i] {
                let ii = (i + 1) % n;
                let h = self.add_edge_between(face[i], face[ii]);
                halfedges[i] = h;
                self.set_face(h ^ 1, NULL);
            }
        }
        let f = self.add_face_slot();
        self.faces[f] = halfedges[n - 1];
        for i in 0..n {
            let ii = (i + 1) % n;
            let v = face[ii];
            self.configure_new_face_corner(
                [
                    v,
                    halfedges[i],
                    halfedges[ii],
                    (usize::from(is_new[i])) | (usize::from(is_new[ii]) << 1),
                ],
                &mut next_cache,
            );
            self.set_face(halfedges[i], f);
        }
        for (h, next) in next_cache {
            self.set_next(h, next);
        }
        for &v in face {
            self.adjust_incoming_halfedge(v);
        }
        f
    }

    fn prepare_face_edges(
        &self,
        face: &[usize],
        halfedges: &mut [usize],
        is_new: &mut [bool],
    ) -> bool {
        for i in 0..face.len() {
            let ii = (i + 1) % face.len();
            if !self.is_isolated(face[i]) && !self.is_border_vertex(face[i]) {
                return false;
            }
            let h = self.find_halfedge(face[i], face[ii]);
            halfedges[i] = h;
            is_new[i] = h == NULL;
            if !is_new[i] && !self.is_border(h) {
                return false;
            }
        }
        true
    }

    fn relink_face_patches(
        &mut self,
        halfedges: &[usize],
        is_new: &[bool],
        next_cache: &mut Vec<(usize, usize)>,
    ) -> bool {
        let n = halfedges.len();
        for i in 0..n {
            let ii = (i + 1) % n;
            if is_new[i] || is_new[ii] {
                continue;
            }
            let inner_prev = halfedges[i];
            let inner_next = halfedges[ii];
            if self.next(inner_prev) == inner_next {
                continue;
            }
            let border_prev = self.find_border_prev(inner_next ^ 1, inner_prev);
            let border_next = self.next(border_prev);
            if border_next == inner_next {
                return false;
            }
            let patch_start = self.next(inner_prev);
            let patch_end = self.prev(inner_next);
            next_cache.push((border_prev, patch_start));
            next_cache.push((patch_end, border_next));
            next_cache.push((inner_prev, inner_next));
        }
        true
    }

    fn find_border_prev(&self, mut border_prev: usize, inner_prev: usize) -> usize {
        loop {
            border_prev = self.next(border_prev) ^ 1;
            if self.is_border(border_prev) && border_prev != inner_prev {
                return border_prev;
            }
        }
    }

    fn configure_new_face_corner(
        &mut self,
        corner: [usize; 4],
        next_cache: &mut Vec<(usize, usize)>,
    ) {
        let [v, inner_prev, inner_next, id] = corner;
        if id == 0 {
            return;
        }
        let outer_prev = inner_next ^ 1;
        let outer_next = inner_prev ^ 1;
        match id {
            1 => {
                let border_prev = self.prev(inner_next);
                next_cache.push((border_prev, outer_next));
                self.vertex_halfedge[v] = border_prev;
            }
            2 => {
                let border_next = self.next(inner_prev);
                next_cache.push((outer_prev, border_next));
                self.vertex_halfedge[v] = outer_prev;
            }
            _ => {
                let mut hv = self.vertex_halfedge[v];
                if hv != NULL && !self.is_border(hv) {
                    hv = self
                        .around_target(hv)
                        .into_iter()
                        .find(|&h| self.is_border(h))
                        .unwrap_or(NULL);
                }
                if hv == NULL {
                    self.vertex_halfedge[v] = outer_prev;
                    next_cache.push((outer_prev, outer_next));
                } else {
                    let border_next = self.next(hv);
                    next_cache.push((hv, outer_next));
                    next_cache.push((outer_prev, border_next));
                }
            }
        }
        next_cache.push((inner_prev, inner_next));
    }

    /// `Euler::can_add_face` (`Euler_operations.h:590-734`).
    fn insert_tip(&mut self, h: usize, h2: usize) {
        let next = self.next(h2);
        self.set_next(h, next);
        self.set_next(h2, h ^ 1);
        let target = self.target(h2);
        self.set_target(h, target);
    }

    fn close_tip(&mut self, h: usize, v: usize) {
        self.set_next(h, h ^ 1);
        self.set_target(h, v);
        self.vertex_halfedge[v] = h;
    }

    pub(super) fn remove_tip(&mut self, h: usize) {
        let next = self.next(self.next(h) ^ 1);
        self.set_next(h, next);
    }

    /// `Euler::add_center_vertex` (`Euler_operations.h:1228-1260`).
    pub(crate) fn add_center_vertex(&mut self, h: usize) -> usize {
        let hnew = self.add_edge();
        let vnew = self.add_vertex();
        self.close_tip(hnew, vnew);
        self.insert_tip(hnew ^ 1, h);
        let face_h = self.face(h);
        self.set_face(hnew, face_h);
        self.faces[face_h] = h;
        let mut h2 = self.next(hnew ^ 1);
        while self.next(h2) != hnew {
            let gnew = self.add_edge();
            self.insert_tip(gnew, hnew);
            self.insert_tip(gnew ^ 1, h2);
            let fnew = self.add_face_slot();
            self.set_face(h2, fnew);
            self.set_face(gnew, fnew);
            self.set_face(self.next(gnew), fnew);
            let face_h2 = self.face(h2);
            self.faces[face_h2] = h2;
            h2 = self.next(gnew ^ 1);
        }
        let face_hnew = self.face(hnew);
        self.set_face(self.next(hnew), face_hnew);
        self.set_vertex_halfedge_of_target(hnew);
        hnew
    }

    /// `Euler::remove_center_vertex` (`Euler_operations.h:1298-1319`).
    /// `Euler::flip_edge` (`Euler_operations.h:1854-1895`).
    pub(crate) fn flip_edge(&mut self, h: usize) {
        let s = self.source(h);
        let t = self.target(h);
        let nh = self.next(h);
        let nnh = self.next(nh);
        let oh = h ^ 1;
        let noh = self.next(oh);
        let nnoh = self.next(noh);
        let s2 = self.target(nh);
        let t2 = self.target(noh);
        let fh = self.face(h);
        let foh = self.face(oh);
        if self.vertex_halfedge[s] == oh {
            self.vertex_halfedge[s] = nnh;
        }
        if self.vertex_halfedge[t] == h {
            self.vertex_halfedge[t] = nnoh;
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
        self.faces[fh] = h;
        self.faces[foh] = oh;
    }

    /// `Euler::remove_face` (`Euler_operations.h:520-563`).
    pub(crate) fn remove_face(&mut self, h: usize) {
        let f = self.face(h);
        let end = h;
        let mut cur = h;
        loop {
            self.set_border(cur);
            let nh = self.next(cur);
            let h_border = self.is_border(cur ^ 1);
            let nh_border = self.is_border(nh ^ 1);
            if h_border && nh_border && self.next(nh ^ 1) == (cur ^ 1) {
                self.remove_vertex(self.target(cur));
                self.remove_edge_if_needed(cur, end);
            } else {
                self.remove_open_corner(cur, nh, end);
            }
            cur = nh;
            if cur == end {
                break;
            }
        }
        self.remove_face_slot(f);
        if self.is_border(h ^ 1) {
            self.remove_edge(h);
        }
    }

    fn remove_open_corner(&mut self, cur: usize, nh: usize, end: usize) {
        let h_border = self.is_border(cur ^ 1);
        let nh_border = self.is_border(nh ^ 1);
        if nh_border {
            let hh = self.next(nh ^ 1) ^ 1;
            self.set_vertex_halfedge_of_target(hh);
            self.remove_tip(cur);
        }
        if h_border {
            let hh = self.next(cur) ^ 1;
            self.set_vertex_halfedge_of_target(hh);
            let tip = self.prev(cur ^ 1);
            self.remove_tip(tip);
            self.remove_edge_if_needed(cur, end);
        }
    }

    fn remove_edge_if_needed(&mut self, cur: usize, end: usize) {
        if cur != end {
            self.remove_edge(cur);
        }
    }

    fn insert_halfedge(&mut self, h: usize, f: usize) {
        let next = self.next(f);
        self.set_next(h, next);
        self.set_next(f, h);
        let face = self.face(f);
        self.set_face(h, face);
    }

    fn split_vertex(&mut self, h1: usize, h2: usize) -> usize {
        let hnew = self.add_edge();
        let hnewopp = hnew ^ 1;
        let vnew = self.add_vertex();
        self.insert_halfedge(hnew, h2);
        self.insert_halfedge(hnewopp, h1);
        let target = self.target(h1);
        self.set_target(hnew, target);
        let end = hnewopp;
        let mut cur = hnewopp;
        loop {
            self.set_target(cur, vnew);
            cur = self.next(cur) ^ 1;
            if cur == end {
                break;
            }
        }
        self.set_vertex_halfedge_of_target(hnew);
        self.set_vertex_halfedge_of_target(end);
        hnew
    }

    /// `Euler::split_edge` (`Euler_operations.h:365-400`).
    pub(crate) fn split_edge(&mut self, h: usize) -> usize {
        let h1 = self.prev(h);
        let h2 = h ^ 1;
        let s = self.split_vertex(h1, h2);
        s ^ 1
    }

    /// `Euler::split_face` (`Euler_operations.h:280-315`).
    pub(crate) fn split_face(&mut self, h1: usize, h2: usize) -> usize {
        let hnew = self.add_edge();
        let fnew = self.add_face_slot();
        self.insert_tip(hnew, h2);
        let ohnew = hnew ^ 1;
        self.insert_tip(ohnew, h1);
        let face = self.face(h1);
        self.set_face(hnew, face);
        self.origins[fnew] = self.origins[face];
        let mut cur = ohnew;
        loop {
            self.set_face(cur, fnew);
            cur = self.next(cur);
            if cur == ohnew {
                break;
            }
        }
        let fh = self.face(hnew);
        self.faces[fh] = hnew;
        let foh = self.face(ohnew);
        self.faces[foh] = ohnew;
        hnew
    }
}
