use super::{Mesh, NULL};

impl Mesh {
    /// `Euler::join_vertex` (`Euler_operations.h:120-160`).
    /// `Euler::collapse_edge` (`Euler_operations.h:1420-1490`).
    /// `Surface_mesh::collect_garbage` (`Surface_mesh.h:2567-2710`).
    pub(crate) fn collect_garbage(&mut self) {
        if !self.garbage {
            return;
        }
        let old_v = self.num_vertices();
        let old_e = self.num_edges();
        let old_f = self.num_faces();
        let mut vmap: Vec<usize> = (0..old_v).collect();
        let mut hmap: Vec<usize> = (0..2 * old_e).collect();
        let mut fmap: Vec<usize> = (0..old_f).collect();
        let mut nv = old_v;
        if old_v > 0 {
            nv = self.compact_vertices(&mut vmap);
        }
        let mut ne = old_e;
        if old_e > 0 {
            ne = self.compact_edges(&mut hmap);
        }
        let nh = 2 * ne;
        let mut nf = old_f;
        if old_f > 0 {
            nf = self.compact_faces(&mut fmap);
        }
        for i in 0..nv {
            if !self.is_isolated(i) {
                let h = self.vertex_halfedge[i];
                self.vertex_halfedge[i] = hmap[h];
            }
        }
        for i in 0..nh {
            if self.halfedges[i].target != NULL {
                self.halfedges[i].target = vmap[self.halfedges[i].target];
            }
            if self.halfedges[i].next != NULL {
                let next = hmap[self.halfedges[i].next];
                let prev = hmap[self.halfedges[i].prev];
                self.halfedges[i].next = next;
                self.halfedges[i].prev = prev;
            }
            if self.halfedges[i].face != NULL {
                self.halfedges[i].face = fmap[self.halfedges[i].face];
            }
        }
        for i in 0..nf {
            if self.faces[i] != NULL {
                self.faces[i] = hmap[self.faces[i]];
            }
        }
        self.points.truncate(nv);
        self.vertex_halfedge.truncate(nv);
        self.vertices_removed.truncate(nv);
        self.halfedges.truncate(nh);
        self.edges_removed.truncate(ne);
        self.faces.truncate(nf);
        self.faces_removed.truncate(nf);
        self.origins.truncate(nf);
        self.vertices_freelist.clear();
        self.edges_freelist.clear();
        self.faces_freelist.clear();
        self.garbage = false;
    }

    fn compact_vertices(&mut self, vmap: &mut [usize]) -> usize {
        let mut i0 = 0usize;
        let mut i1 = self.vertices_removed.len() - 1;
        loop {
            i0 = skip_live(&self.vertices_removed, i0, i1);
            i1 = skip_removed(&self.vertices_removed, i0, i1);
            if i0 >= i1 {
                break;
            }
            self.points.swap(i0, i1);
            self.vertex_halfedge.swap(i0, i1);
            self.vertices_removed.swap(i0, i1);
            vmap.swap(i0, i1);
        }
        if self.vertices_removed[i0] {
            i0
        } else {
            i0 + 1
        }
    }

    fn compact_edges(&mut self, hmap: &mut [usize]) -> usize {
        let mut i0 = 0usize;
        let mut i1 = self.edges_removed.len() - 1;
        loop {
            i0 = skip_live(&self.edges_removed, i0, i1);
            i1 = skip_removed(&self.edges_removed, i0, i1);
            if i0 >= i1 {
                break;
            }
            self.edges_removed.swap(i0, i1);
            self.halfedges.swap(2 * i0, 2 * i1);
            self.halfedges.swap(2 * i0 + 1, 2 * i1 + 1);
            hmap.swap(2 * i0, 2 * i1);
            hmap.swap(2 * i0 + 1, 2 * i1 + 1);
        }
        if self.edges_removed[i0] { i0 } else { i0 + 1 }
    }

    fn compact_faces(&mut self, fmap: &mut [usize]) -> usize {
        let mut i0 = 0usize;
        let mut i1 = self.faces_removed.len() - 1;
        loop {
            i0 = skip_live(&self.faces_removed, i0, i1);
            i1 = skip_removed(&self.faces_removed, i0, i1);
            if i0 >= i1 {
                break;
            }
            self.faces.swap(i0, i1);
            self.faces_removed.swap(i0, i1);
            self.origins.swap(i0, i1);
            fmap.swap(i0, i1);
        }
        if self.faces_removed[i0] { i0 } else { i0 + 1 }
    }
}

fn skip_live(removed: &[bool], mut i0: usize, i1: usize) -> usize {
    while !removed[i0] && i0 < i1 {
        i0 += 1;
    }
    i0
}

fn skip_removed(removed: &[bool], i0: usize, mut i1: usize) -> usize {
    while removed[i1] && i0 < i1 {
        i1 -= 1;
    }
    i1
}
