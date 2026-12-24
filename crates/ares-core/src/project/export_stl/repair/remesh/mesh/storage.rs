//! `CGAL::Surface_mesh` connectivity and `Euler_operations` used by the
//! local self-intersection remesher (`Surface_mesh.h`, `Euler_operations.h`).

use super::super::super::Face;

pub(crate) const NULL: usize = usize::MAX;

#[derive(Clone, Copy)]
pub(crate) struct Halfedge {
    pub(crate) next: usize,
    pub(crate) prev: usize,
    pub(crate) face: usize,
    pub(crate) target: usize,
}

impl Halfedge {
    fn new() -> Self {
        Self {
            next: NULL,
            prev: NULL,
            face: NULL,
            target: NULL,
        }
    }
}

#[derive(Clone)]
pub(crate) struct Mesh {
    pub(crate) points: Vec<[f64; 3]>,
    pub(crate) vertex_halfedge: Vec<usize>,
    pub(crate) vertices_removed: Vec<bool>,
    pub(crate) halfedges: Vec<Halfedge>,
    pub(crate) edges_removed: Vec<bool>,
    pub(crate) faces: Vec<usize>,
    pub(crate) faces_removed: Vec<bool>,
    /// The input face each face comes from, or `NULL`.
    pub(crate) origins: Vec<usize>,
    pub(crate) vertices_freelist: Vec<usize>,
    pub(crate) edges_freelist: Vec<usize>,
    pub(crate) faces_freelist: Vec<usize>,
    pub(crate) garbage: bool,
}

impl Mesh {
    pub(crate) fn new() -> Self {
        Self {
            points: Vec::new(),
            vertex_halfedge: Vec::new(),
            vertices_removed: Vec::new(),
            halfedges: Vec::new(),
            edges_removed: Vec::new(),
            faces: Vec::new(),
            faces_removed: Vec::new(),
            origins: Vec::new(),
            vertices_freelist: Vec::new(),
            edges_freelist: Vec::new(),
            faces_freelist: Vec::new(),
            garbage: false,
        }
    }

    /// The mesh `polygon_soup_to_polygon_mesh` builds from vertices and
    /// face triples: vertices first in slot order, then `Euler::add_face`
    /// for each triangle in face order.
    pub(crate) fn from_shell(shell_vertices: &[[f64; 3]], faces: &[Face]) -> Self {
        let mut mesh = Self::new();
        for &p in shell_vertices {
            let v = mesh.add_vertex();
            mesh.points[v] = p.map(f64::from);
        }
        for &face in faces {
            let f = mesh.add_face(&face);
            debug_assert_ne!(f, NULL);
        }
        mesh
    }

    pub(crate) fn from_points_faces(points: &[[f64; 3]], faces: &[Face]) -> Self {
        let mut mesh = Self::new();
        for &p in points {
            let v = mesh.add_vertex();
            mesh.points[v] = p;
        }
        for &face in faces {
            let f = mesh.add_face(&face);
            debug_assert_ne!(f, NULL);
        }
        mesh
    }

    pub(crate) fn add_vertex(&mut self) -> usize {
        if let Some(v) = self.vertices_freelist.pop() {
            self.vertex_halfedge[v] = NULL;
            self.points[v] = [0.0; 3];
            self.vertices_removed[v] = false;
            v
        } else {
            let v = self.points.len();
            self.points.push([0.0; 3]);
            self.vertex_halfedge.push(NULL);
            self.vertices_removed.push(false);
            v
        }
    }

    pub(crate) fn add_edge(&mut self) -> usize {
        if let Some(h) = self.edges_freelist.pop() {
            let e = h >> 1;
            self.halfedges[h] = Halfedge::new();
            self.halfedges[h ^ 1] = Halfedge::new();
            self.edges_removed[e] = false;
            h
        } else {
            let h = self.halfedges.len();
            self.halfedges.push(Halfedge::new());
            self.halfedges.push(Halfedge::new());
            self.edges_removed.push(false);
            h
        }
    }

    pub(crate) fn add_edge_between(&mut self, from: usize, to: usize) -> usize {
        let h = self.add_edge();
        self.set_target(h, to);
        self.set_target(h ^ 1, from);
        h
    }

    pub(crate) fn add_face_slot(&mut self) -> usize {
        if let Some(f) = self.faces_freelist.pop() {
            self.faces[f] = NULL;
            self.faces_removed[f] = false;
            self.origins[f] = NULL;
            f
        } else {
            let f = self.faces.len();
            self.faces.push(NULL);
            self.faces_removed.push(false);
            self.origins.push(NULL);
            f
        }
    }

    pub(crate) fn remove_vertex(&mut self, v: usize) {
        self.vertices_removed[v] = true;
        self.vertex_halfedge[v] = NULL;
        self.vertices_freelist.push(v);
        self.garbage = true;
    }

    pub(crate) fn remove_edge(&mut self, h: usize) {
        let e = h >> 1;
        self.edges_removed[e] = true;
        self.edges_freelist.push(e << 1);
        self.garbage = true;
    }

    pub(crate) fn remove_face_slot(&mut self, f: usize) {
        self.faces_removed[f] = true;
        self.faces[f] = NULL;
        self.faces_freelist.push(f);
        self.garbage = true;
    }

    pub(crate) fn is_removed_vertex(&self, v: usize) -> bool {
        self.vertices_removed[v]
    }
    pub(crate) fn is_removed_edge(&self, h: usize) -> bool {
        self.edges_removed[h >> 1]
    }
    pub(crate) fn is_removed_face(&self, f: usize) -> bool {
        self.faces_removed[f]
    }
    pub(crate) fn num_vertices(&self) -> usize {
        self.points.len()
    }
    pub(crate) fn num_edges(&self) -> usize {
        self.edges_removed.len()
    }
    pub(crate) fn num_faces(&self) -> usize {
        self.faces.len()
    }

    pub(crate) fn vertex_halfedge(&self, v: usize) -> usize {
        self.vertex_halfedge[v]
    }
    pub(crate) fn halfedge(&self, f: usize) -> usize {
        self.faces[f]
    }
    pub(crate) fn set_halfedge_of_vertex(&mut self, v: usize, h: usize) {
        self.vertex_halfedge[v] = h;
    }
    pub(crate) fn set_halfedge_of_face(&mut self, f: usize, h: usize) {
        self.faces[f] = h;
    }
    pub(crate) fn target(&self, h: usize) -> usize {
        self.halfedges[h].target
    }
    pub(crate) fn set_target(&mut self, h: usize, v: usize) {
        self.halfedges[h].target = v;
    }
    pub(crate) fn source(&self, h: usize) -> usize {
        self.halfedges[h ^ 1].target
    }
    pub(crate) fn face(&self, h: usize) -> usize {
        self.halfedges[h].face
    }
    pub(crate) fn set_face(&mut self, h: usize, f: usize) {
        self.halfedges[h].face = f;
    }
    pub(crate) fn next(&self, h: usize) -> usize {
        self.halfedges[h].next
    }
    pub(crate) fn prev(&self, h: usize) -> usize {
        self.halfedges[h].prev
    }
    pub(crate) fn set_next(&mut self, h: usize, next: usize) {
        if h != NULL {
            self.halfedges[h].next = next;
            if next != NULL {
                self.halfedges[next].prev = h;
            }
        }
    }
    pub(crate) fn remove_face_low(&mut self, f: usize) {
        self.remove_face_slot(f);
    }
    pub(crate) fn clear_all(&mut self) {
        *self = Self::new();
    }
}
