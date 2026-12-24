//! Minimal halfedge mesh matching CGAL `Surface_mesh` connectivity,
//! face anchors, and freelist recycling for `repair_degeneracies.h`.

use std::collections::{BTreeSet, HashMap, HashSet};

use super::{super::surface::Surface, Face};

pub(super) const NULL: usize = usize::MAX;

#[derive(Clone, Copy)]
struct Halfedge {
    next: usize,
    prev: usize,
    face: usize,
    target: usize,
}

impl Halfedge {
    fn empty() -> Self {
        Self {
            next: NULL,
            prev: NULL,
            face: NULL,
            target: NULL,
        }
    }
}

pub(super) struct Mesh {
    points: Vec<[f64; 3]>,
    pub(super) vertex_halfedge: Vec<usize>,
    vertices_freelist: Vec<usize>,
    halfedges: Vec<Halfedge>,
    edges_freelist: Vec<usize>,
    faces: Vec<Option<usize>>,
    faces_freelist: Vec<usize>,
    pub(super) origins: Vec<Option<usize>>,
    sources: Vec<Option<usize>>,
    original: Vec<(usize, [f64; 3])>,
}

impl Mesh {
    /// Build the initial mesh without the `dropped` faces. Vertices are
    /// renumbered in ascending original index order, matching CGAL's
    /// sorted unique extraction.
    pub(super) fn from_surface(
        vertices: &[[f64; 3]],
        surface: &Surface,
        dropped: &[usize],
    ) -> Self {
        let gone: HashSet<usize> = dropped.iter().copied().collect();
        let live: Vec<(usize, Face)> = surface
            .faces
            .iter()
            .copied()
            .enumerate()
            .filter(|(slot, _)| !gone.contains(slot))
            .collect();
        let used: BTreeSet<usize> = live.iter().flat_map(|&(_, face)| face).collect();
        let map: HashMap<usize, usize> = used
            .iter()
            .enumerate()
            .map(|(mesh, &original)| (original, mesh))
            .collect();
        let original: Vec<(usize, [f64; 3])> =
            used.iter().map(|&index| (index, vertices[index])).collect();
        let slots = surface.faces.len();
        let mut mesh = Self {
            points: original.iter().map(|&(_, point)| point).collect(),
            vertex_halfedge: vec![NULL; original.len()],
            vertices_freelist: Vec::new(),
            halfedges: vec![Halfedge::empty(); 2 * surface.edge_count()],
            edges_freelist: surface.free_edges.iter().map(|&edge| 2 * edge).collect(),
            faces: vec![None; slots],
            faces_freelist: dropped.to_vec(),
            origins: vec![None; slots],
            sources: original.iter().map(|&(index, _)| Some(index)).collect(),
            original,
        };
        for (slot, face) in live {
            let vs = face.map(|index| map[&index]);
            let mut hs = [0; 3];
            for (i, &u) in vs.iter().enumerate() {
                hs[i] = mesh.side(surface.edges[slot][i], u, vs[(i + 1) % 3]);
            }
            for &h in &hs {
                mesh.set_face(h, slot);
            }
            for i in 0..3 {
                mesh.set_next(hs[i], hs[(i + 1) % 3]);
            }
            mesh.faces[slot] = Some(hs[2]);
            mesh.origins[slot] = Some(slot);
        }
        for (&edge, border) in &surface.borders {
            mesh.set_next(mesh.border(edge), mesh.border(border.next));
        }
        for v in 0..mesh.points.len() {
            let chosen = mesh.initial_vertex_halfedge(v);
            mesh.vertex_halfedge[v] = chosen;
        }
        mesh
    }

    /// The side of `edge` that runs from `u` to `v`; its first use sets the ends.
    fn side(&mut self, edge: usize, u: usize, v: usize) -> usize {
        let h = 2 * edge;
        if self.target(h) == NULL {
            self.set_target(h, v);
            self.set_target(h ^ 1, u);
        }
        h ^ usize::from(self.target(h) != v)
    }

    /// The side of a border edge that has no face.
    fn border(&self, edge: usize) -> usize {
        let h = 2 * edge;
        h ^ usize::from(self.face(h) != NULL)
    }

    fn initial_vertex_halfedge(&self, vertex: usize) -> usize {
        if let Some(border) = (0..self.halfedges.len())
            .rev()
            .find(|&h| self.target(h) == vertex && self.face(h) == NULL)
        {
            return border;
        }
        (0..self.halfedges.len())
            .find(|&h| self.target(h) == vertex)
            .unwrap_or(NULL)
    }

    pub(super) fn face_anchor(&self, face: usize) -> Option<usize> {
        self.faces.get(face).copied().flatten()
    }

    pub(super) fn point(&self, vertex: usize) -> [f64; 3] {
        self.points[vertex]
    }

    pub(super) fn set_point(&mut self, vertex: usize, point: [f64; 3]) {
        self.points[vertex] = point;
    }

    pub(super) fn source(&self, h: usize) -> usize {
        self.target(h ^ 1)
    }

    pub(super) fn target(&self, h: usize) -> usize {
        self.halfedges[h].target
    }

    pub(super) fn next(&self, h: usize) -> usize {
        self.halfedges[h].next
    }

    pub(super) fn prev(&self, h: usize) -> usize {
        self.halfedges[h].prev
    }

    pub(super) fn face(&self, h: usize) -> usize {
        self.halfedges[h].face
    }

    pub(super) fn opposite(&self, h: usize) -> usize {
        h ^ 1
    }

    pub(super) fn halfedge_of_vertex(&self, vertex: usize) -> usize {
        self.vertex_halfedge[vertex]
    }

    pub(super) fn set_vertex_halfedge_for(&mut self, vertex: usize, h: usize) {
        self.vertex_halfedge[vertex] = h;
    }

    pub(super) fn set_vertex_halfedge_of(&mut self, h: usize) {
        let vertex = self.target(h);
        self.vertex_halfedge[vertex] = h;
    }

    pub(super) fn set_face(&mut self, h: usize, face: usize) {
        self.halfedges[h].face = face;
    }

    pub(super) fn set_target(&mut self, h: usize, target: usize) {
        self.halfedges[h].target = target;
    }

    pub(super) fn set_next(&mut self, h: usize, next: usize) {
        if h != NULL {
            self.halfedges[h].next = next;
            if next != NULL {
                self.halfedges[next].prev = h;
            }
        }
    }

    pub(super) fn set_face_anchor(&mut self, face: usize, h: usize) {
        self.faces[face] = Some(h);
    }

    pub(super) fn around_face(&self, start: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut h = start;
        loop {
            out.push(h);
            h = self.next(h);
            if h == start || h == NULL {
                break;
            }
        }
        out
    }

    pub(super) fn around_target_from(&self, start: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut h = start;
        loop {
            out.push(h);
            let next = self.next(h);
            if next == NULL {
                break;
            }
            h = self.opposite(next);
            if h == start || h == NULL {
                break;
            }
        }
        out
    }

    pub(super) fn is_border_vertex(&self, vertex: usize) -> bool {
        self.around_target_vertex(vertex)
            .into_iter()
            .any(|h| self.face(h) == NULL)
    }

    pub(super) fn degree(&self, vertex: usize) -> usize {
        self.around_target_vertex(vertex).len()
    }

    pub(super) fn around_target_vertex(&self, vertex: usize) -> Vec<usize> {
        let start = self.vertex_halfedge[vertex];
        if start == NULL {
            Vec::new()
        } else {
            self.around_target_from(start)
        }
    }

    pub(super) fn find_halfedge(&self, u: usize, v: usize) -> Option<usize> {
        let start = self.vertex_halfedge.get(v).copied().unwrap_or(NULL);
        if start == NULL {
            return None;
        }
        self.around_target_from(start)
            .into_iter()
            .find(|&h| self.source(h) == u)
    }

    pub(super) fn has_edge(&self, u: usize, v: usize) -> bool {
        self.find_halfedge(u, v).is_some() || self.find_halfedge(v, u).is_some()
    }

    pub(super) fn add_edge(&mut self) -> usize {
        if let Some(index) = self.edges_freelist.pop() {
            self.halfedges[index] = Halfedge::empty();
            self.halfedges[index + 1] = Halfedge::empty();
            index
        } else {
            let index = self.halfedges.len();
            self.halfedges.push(Halfedge::empty());
            self.halfedges.push(Halfedge::empty());
            index
        }
    }

    pub(super) fn add_vertex(&mut self) -> usize {
        if let Some(vertex) = self.vertices_freelist.pop() {
            self.vertex_halfedge[vertex] = NULL;
            self.points[vertex] = [0.0; 3];
            self.sources[vertex] = None;
            vertex
        } else {
            let vertex = self.points.len();
            self.points.push([0.0; 3]);
            self.vertex_halfedge.push(NULL);
            self.sources.push(None);
            vertex
        }
    }

    pub(super) fn add_face(&mut self) -> usize {
        if let Some(face) = self.faces_freelist.pop() {
            self.faces[face] = None;
            self.origins[face] = None;
            face
        } else {
            let face = self.faces.len();
            self.faces.push(None);
            self.origins.push(None);
            face
        }
    }

    pub(super) fn remove_face(&mut self, face: usize) {
        self.faces[face] = None;
        self.faces_freelist.push(face);
    }

    pub(super) fn remove_edge(&mut self, h: usize) {
        self.edges_freelist.push(h & !1);
    }

    pub(super) fn remove_vertex(&mut self, vertex: usize) {
        self.vertex_halfedge[vertex] = NULL;
        self.vertices_freelist.push(vertex);
    }

    pub(super) fn ares_vertex(&self, vertex: usize) -> usize {
        if let Some(index) = self.sources[vertex] {
            return index;
        }
        let point = self.points[vertex];
        self.original
            .iter()
            .find(|&&(_, candidate)| candidate == point)
            .map_or(0, |&(index, _)| index)
    }

    /// The final faces in slot order as CGAL halfedge-target triples, and
    /// the original slot whose provenance each of them inherits.
    pub(super) fn into_surface(self) -> (Surface, Vec<Option<usize>>) {
        let (mut faces, mut edges, mut origins) = (Vec::new(), Vec::new(), Vec::new());
        for (slot, anchor) in self.faces.iter().enumerate() {
            let Some(h) = *anchor else { continue };
            let h1 = self.next(h);
            let h2 = self.next(h1);
            faces.push([h, h1, h2].map(|h| self.ares_vertex(self.target(h))));
            edges.push([h1 / 2, h2 / 2, h / 2]);
            origins.push(self.origins[slot]);
        }
        let next = |edge| self.next(self.border(edge)) / 2;
        (Surface::with_links(faces, edges, next), origins)
    }
}
