//! Minimal halfedge mesh matching CGAL `Surface_mesh` connectivity,
//! face anchors, and freelist recycling for `repair_degeneracies.h`.

use std::collections::{BTreeSet, HashMap};

use super::Face;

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
    points: Vec<[f32; 3]>,
    pub(super) vertex_halfedge: Vec<usize>,
    vertices_freelist: Vec<usize>,
    halfedges: Vec<Halfedge>,
    edges_freelist: Vec<usize>,
    faces: Vec<Option<usize>>,
    faces_freelist: Vec<usize>,
    pub(super) origins: Vec<Option<usize>>,
    sources: Vec<Option<usize>>,
    original: Vec<(usize, [f32; 3])>,
}

impl Mesh {
    /// Build the initial mesh from live faces in slot order. Vertices are
    /// renumbered in ascending original index order, matching CGAL's
    /// sorted unique extraction.
    pub(super) fn from_faces(vertices: &[[f32; 3]], live: &[Option<Face>]) -> Self {
        let used: BTreeSet<usize> = live
            .iter()
            .flatten()
            .flat_map(|face| face.iter().copied())
            .collect();
        let map: HashMap<usize, usize> = used
            .iter()
            .enumerate()
            .map(|(mesh, &original)| (original, mesh))
            .collect();
        let original: Vec<(usize, [f32; 3])> =
            used.iter().map(|&index| (index, vertices[index])).collect();
        let mut mesh = Self {
            points: original.iter().map(|&(_, point)| point).collect(),
            vertex_halfedge: vec![NULL; original.len()],
            vertices_freelist: Vec::new(),
            halfedges: Vec::new(),
            edges_freelist: Vec::new(),
            faces: vec![None; live.len()],
            faces_freelist: Vec::new(),
            origins: vec![None; live.len()],
            sources: original.iter().map(|&(index, _)| Some(index)).collect(),
            original,
        };
        for (slot, face) in live.iter().enumerate() {
            if face.is_none() {
                mesh.faces_freelist.push(slot);
            }
        }
        for (slot, face) in live.iter().enumerate() {
            let Some(face) = face else { continue };
            let vs = face.map(|index| map[&index]);
            let mut hs = [0; 3];
            for (i, &u) in vs.iter().enumerate() {
                let v = vs[(i + 1) % 3];
                let existing = (0..mesh.halfedges.len())
                    .find(|&h| mesh.target(h) == v && mesh.target(h ^ 1) == u);
                hs[i] = match existing {
                    Some(h) => h,
                    None => mesh.add_edge_between(u, v),
                };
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
        let borders: Vec<usize> = (0..mesh.halfedges.len())
            .filter(|&h| mesh.halfedges[h].target != NULL && mesh.face(h) == NULL)
            .collect();
        for &h in &borders {
            let source = mesh.source(h);
            if let Some(&next) = borders.iter().find(|&&other| mesh.target(other) == source) {
                mesh.set_next(h, next);
            }
        }
        for v in 0..mesh.points.len() {
            let chosen = mesh.initial_vertex_halfedge(v);
            mesh.vertex_halfedge[v] = chosen;
        }
        mesh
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

    pub(super) fn point(&self, vertex: usize) -> [f32; 3] {
        self.points[vertex]
    }

    pub(super) fn set_point(&mut self, vertex: usize, point: [f32; 3]) {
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

    fn add_edge_between(&mut self, source: usize, target: usize) -> usize {
        let h = self.add_edge();
        self.set_target(h, target);
        self.set_target(h ^ 1, source);
        h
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

    /// Final faces in slot order as CGAL halfedge-target triples,
    /// paired with the original slot whose provenance they inherit.
    pub(super) fn triples(&self) -> Vec<(usize, Face, Option<usize>)> {
        let mut out = Vec::new();
        for (slot, anchor) in self.faces.iter().enumerate() {
            let Some(h) = *anchor else { continue };
            let h1 = self.next(h);
            let h2 = self.next(h1);
            out.push((
                slot,
                [
                    self.ares_vertex(self.target(h)),
                    self.ares_vertex(self.target(h1)),
                    self.ares_vertex(self.target(h2)),
                ],
                self.origins[slot],
            ));
        }
        out
    }
}
