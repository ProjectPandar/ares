use super::{Mesh, NULL};

impl Mesh {
    pub(crate) fn is_border(&self, h: usize) -> bool {
        h == NULL || self.face(h) == NULL
    }
    pub(crate) fn is_border_vertex(&self, v: usize) -> bool {
        let h = self.vertex_halfedge[v];
        if h == NULL {
            return true;
        }
        let mut cur = h;
        loop {
            if self.is_border(cur) {
                return true;
            }
            cur = self.next(cur) ^ 1;
            if cur == h {
                return false;
            }
        }
    }
    pub(crate) fn is_isolated(&self, v: usize) -> bool {
        self.vertex_halfedge[v] == NULL
    }
    pub(crate) fn set_border(&mut self, h: usize) {
        self.set_face(h, NULL);
    }
    pub(crate) fn set_vertex_halfedge_of_target(&mut self, h: usize) {
        if h != NULL {
            let v = self.target(h);
            self.vertex_halfedge[v] = h;
        }
    }
    pub(crate) fn next_around_target(&self, h: usize) -> usize {
        self.next(h) ^ 1
    }

    pub(crate) fn around_face(&self, start: usize) -> Vec<usize> {
        let mut out = Vec::new();
        if start == NULL {
            return out;
        }
        let mut h = start;
        loop {
            out.push(h);
            h = self.next(h);
            if h == start {
                break;
            }
        }
        out
    }

    pub(crate) fn around_target(&self, start: usize) -> Vec<usize> {
        let mut out = Vec::new();
        if start == NULL {
            return out;
        }
        let anchor = start;
        let mut h = start;
        loop {
            out.push(h);
            h = self.next_around_target(h);
            if h == anchor {
                break;
            }
        }
        out
    }

    pub(crate) fn around_vertex(&self, v: usize) -> Vec<usize> {
        self.around_target(self.vertex_halfedge[v])
    }

    pub(crate) fn find_halfedge(&self, from: usize, to: usize) -> usize {
        let start = self.vertex_halfedge[to];
        if start == NULL {
            return NULL;
        }
        self.find_around_target(start, from)
    }

    fn find_around_target(&self, start: usize, from: usize) -> usize {
        let mut h = start;
        loop {
            if self.source(h) == from {
                return h;
            }
            h = self.next_around_target(h);
            if h == start {
                return NULL;
            }
        }
    }

    pub(crate) fn has_edge(&self, a: usize, b: usize) -> bool {
        self.find_halfedge(a, b) != NULL
    }

    pub(crate) fn point(&self, v: usize) -> [f64; 3] {
        self.points[v]
    }
    pub(crate) fn set_point(&mut self, v: usize, p: [f64; 3]) {
        self.points[v] = p;
    }
    pub(crate) fn face_anchor(&self, f: usize) -> usize {
        self.faces[f]
    }
    pub(crate) fn set_face_anchor(&mut self, f: usize, h: usize) {
        self.faces[f] = h;
    }
    pub(crate) fn halfedge_of_vertex(&self, v: usize) -> usize {
        self.vertex_halfedge[v]
    }
    pub(crate) fn set_vertex_halfedge_for(&mut self, v: usize, h: usize) {
        self.vertex_halfedge[v] = h;
    }
    pub(crate) fn around_target_from(&self, start: usize) -> Vec<usize> {
        self.around_target(start)
    }
    pub(crate) fn around_target_vertex(&self, v: usize) -> Vec<usize> {
        self.around_target(self.vertex_halfedge[v])
    }

    pub(crate) fn adjust_incoming_halfedge(&mut self, v: usize) {
        let mut h = self.vertex_halfedge[v];
        if h == NULL {
            return;
        }
        if self.target(h) != v {
            h ^= 1;
            self.vertex_halfedge[v] = h;
        }
        if let Some(border) = self.first_border_around(h) {
            self.vertex_halfedge[v] = border;
        }
    }

    fn first_border_around(&self, start: usize) -> Option<usize> {
        let mut h = start;
        loop {
            if self.is_border(h) {
                return Some(h);
            }
            h = self.next_around_target(h);
            if h == start {
                return None;
            }
        }
    }

    /// Connectivity checks approximating `is_valid_polygon_mesh` and
    /// `is_closed` after collection.
    pub(crate) fn is_valid(&self) -> bool {
        for f in 0..self.faces.len() {
            if self.faces_removed[f] {
                continue;
            }
            let h = self.faces[f];
            if h == NULL || self.halfedges[h].face != f {
                return false;
            }
            if !self.around_face(h).into_iter().all(|hh| {
                self.halfedges[hh].face == f
                    && self.halfedges[hh].target != NULL
                    && self.halfedges[hh].next != NULL
            }) {
                return false;
            }
        }
        for v in 0..self.points.len() {
            if self.vertices_removed[v] {
                continue;
            }
            let h = self.vertex_halfedge[v];
            if h != NULL && (self.halfedges[h].target != v || self.halfedges[h].next == NULL) {
                return false;
            }
        }
        for h in 0..self.halfedges.len() {
            if self.edges_removed[h >> 1] {
                continue;
            }
            let x = &self.halfedges[h];
            if x.target == NULL || x.next == NULL {
                return false;
            }
            if x.face != NULL && (x.face >= self.faces.len() || self.faces_removed[x.face]) {
                return false;
            }
            if self.halfedges[x.next].prev != h {
                return false;
            }
        }
        true
    }

    pub(crate) fn is_closed(&self) -> bool {
        for h in 0..self.halfedges.len() {
            if !self.edges_removed[h >> 1] && self.halfedges[h].face == NULL {
                return false;
            }
        }
        true
    }

    pub(crate) fn signed_volume(&self) -> f64 {
        let mut vol = 0.0;
        for f in 0..self.faces.len() {
            if self.faces_removed[f] {
                continue;
            }
            let h = self.faces[f];
            let a = self.points[self.source(h)];
            let b = self.points[self.target(h)];
            let c = self.points[self.target(self.next(h))];
            vol += b[0] * c[1] * a[2] - b[0] * c[2] * a[1] + b[1] * c[2] * a[0]
                - b[1] * c[0] * a[2]
                + b[2] * c[0] * a[1]
                - b[2] * c[1] * a[0];
        }
        vol / 6.0
    }

    pub(crate) fn face_area(&self) -> f64 {
        let mut area = 0.0;
        for f in 0..self.faces.len() {
            if self.faces_removed[f] {
                continue;
            }
            let h = self.faces[f];
            let a = self.points[self.source(h)];
            let b = self.points[self.target(h)];
            let c = self.points[self.target(self.next(h))];
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            area += (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt() * 0.5;
        }
        area
    }

    /// Live face vertices in `vertices_around_face` order.
    pub(crate) fn face_vertices(&self, f: usize) -> [usize; 3] {
        let h = self.faces[f];
        [
            self.target(h),
            self.target(self.next(h)),
            self.target(self.next(self.next(h))),
        ]
    }

    pub(crate) fn face_halfedges(&self, f: usize) -> [usize; 3] {
        let h = self.faces[f];
        let h1 = self.next(h);
        [h, h1, self.next(h1)]
    }

    pub(crate) fn live_vertices(&self) -> Vec<usize> {
        (0..self.points.len())
            .filter(|&v| !self.vertices_removed[v])
            .collect()
    }

    pub(crate) fn live_faces(&self) -> Vec<usize> {
        (0..self.faces.len())
            .filter(|&f| !self.faces_removed[f])
            .collect()
    }
}
