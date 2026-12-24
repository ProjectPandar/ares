use super::{Mesh, NULL};

impl Mesh {
    pub(crate) fn can_add_face(&self, face: &[usize]) -> bool {
        let n = face.len();
        let mut sorted = face.to_vec();
        sorted.sort_unstable();
        if sorted.windows(2).any(|pair| pair[0] == pair[1]) || n < 3 {
            return false;
        }
        if !(0..n).all(|i| self.face_edge_is_open(face[i], face[(i + 1) % n])) {
            return false;
        }
        if !face
            .iter()
            .all(|&v| self.vertex_halfedge[v] == NULL || self.is_border_vertex(v))
        {
            return false;
        }
        (0..n).all(|i| self.can_add_around_vertex(face, i))
    }

    fn face_edge_is_open(&self, from: usize, to: usize) -> bool {
        let h = self.find_halfedge(from, to);
        h == NULL || self.is_border(h)
    }

    fn can_add_around_vertex(&self, face: &[usize], i: usize) -> bool {
        let n = face.len();
        let prev_v = face[(i + n - 1) % n];
        let next_v = face[(i + 1) % n];
        let mut hv = self.vertex_halfedge[face[i]];
        if hv == NULL
            || self.vertex_halfedge[prev_v] == NULL
            || self.vertex_halfedge[next_v] == NULL
        {
            return true;
        }
        let start = hv;
        let mut prev_hd = NULL;
        hv = self.next(hv) ^ 1;
        loop {
            if self.target(hv ^ 1) == prev_v {
                prev_hd = hv;
                break;
            }
            hv = self.next(hv) ^ 1;
            if hv == start {
                break;
            }
        }
        if prev_hd == NULL {
            return true;
        }
        hv = self.next(hv) ^ 1;
        if self.target(hv ^ 1) == next_v {
            return true;
        }
        let next_hd = self.find_next_vertex_around(prev_hd, hv, next_v);
        if next_hd == NULL {
            return true;
        }
        let end = self.advance_to_border(prev_hd, hv);
        end != prev_hd
    }

    fn find_next_vertex_around(&self, prev_hd: usize, mut hv: usize, next_v: usize) -> usize {
        loop {
            if self.target(hv ^ 1) == next_v {
                return hv ^ 1;
            }
            hv = self.next(hv) ^ 1;
            if hv == prev_hd {
                return NULL;
            }
        }
    }

    fn advance_to_border(&self, prev_hd: usize, mut hv: usize) -> usize {
        loop {
            hv = self.next(hv) ^ 1;
            if self.is_border(hv ^ 1) || hv == prev_hd {
                return hv;
            }
        }
    }
}
