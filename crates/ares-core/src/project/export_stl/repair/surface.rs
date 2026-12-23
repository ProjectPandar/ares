//! One unit while its borders change. Edge indices and border links follow
//! `CGAL::Surface_mesh`: their order decides where a loop starts and which
//! edge of a stitched pair stays.

use std::collections::{BTreeMap, HashMap};

use super::Face;

#[derive(Default)]
pub(super) struct Surface {
    pub(super) faces: Vec<Face>,
    /// The edge from each corner to the next one.
    pub(super) edges: Vec<[usize; 3]>,
    /// Border halfedges by edge index.
    pub(super) borders: BTreeMap<usize, Border>,
    edge_count: usize,
    /// `Surface_mesh` reuses the slot removed last (Surface_mesh.h:1004-1023).
    pub(super) free_edges: Vec<usize>,
    pub(super) free_vertices: Vec<usize>,
}

/// A border halfedge runs against the edge of its incident face.
#[derive(Clone, Copy)]
pub(super) struct Border {
    pub(super) face: usize,
    pub(super) next: usize,
    pub(super) prev: usize,
}

impl Border {
    fn alone(face: usize, edge: usize) -> Self {
        Self {
            face,
            next: edge,
            prev: edge,
        }
    }
}

impl Surface {
    /// Number the edges in first-use order, as polygon_soup_to_polygon_mesh does.
    /// `None` when an edge has more than two uses, or when two border edges
    /// leave one vertex, so that the links are not known.
    pub(super) fn new(faces: Vec<Face>) -> Option<Self> {
        let mut index = HashMap::new();
        let edges = faces
            .iter()
            .map(|&[a, b, c]| {
                [(a, b), (b, c), (c, a)].map(|(from, to)| {
                    let next = index.len();
                    let key = (from.min(to), from.max(to));
                    let (edge, count) = index.entry(key).or_insert((next, 0));
                    *count += 1;
                    *edge
                })
            })
            .collect();
        if index.into_values().any(|(_, count)| count > 2) {
            return None;
        }
        let mut surface = Self::with_links(faces, edges, |edge| edge);
        let borders: Vec<_> = surface.borders.keys().copied().collect();
        let mut leaving = HashMap::new();
        for &edge in &borders {
            if leaving.insert(surface.ends(edge).0, edge).is_some() {
                return None;
            }
        }
        for edge in borders {
            let next = *leaving.get(&surface.ends(edge).1)?;
            surface.link(edge, next);
        }
        Some(surface)
    }

    /// `next` follows the border from one edge to the next.
    pub(super) fn with_links(
        faces: Vec<Face>,
        edges: Vec<[usize; 3]>,
        next: impl Fn(usize) -> usize,
    ) -> Self {
        let edge_count = edges.iter().flatten().max().map_or(0, |&last| last + 1);
        let mut uses = vec![(0, 0); edge_count];
        for (face, edge) in edges
            .iter()
            .enumerate()
            .flat_map(|(f, e)| e.map(|e| (f, e)))
        {
            uses[edge] = (uses[edge].0 + 1, face);
        }
        let open = |&(_, (count, _)): &(usize, (i32, usize))| count == 1;
        let borders = uses.into_iter().enumerate().filter(open);
        let mut surface = Self {
            faces,
            edges,
            borders: borders
                .map(|(edge, (_, face))| (edge, Border::alone(face, edge)))
                .collect(),
            edge_count,
            free_edges: Vec::new(),
            free_vertices: Vec::new(),
        };
        for edge in surface.borders.keys().copied().collect::<Vec<_>>() {
            surface.link(edge, next(edge));
        }
        surface
    }

    /// `Euler::remove_face` (Euler_operations.h:520-563) from its first border
    /// edge after the closing one. `across` holds the faces behind the edges.
    /// The slot in `faces` stays for the caller to drop.
    pub(super) fn remove_face(&mut self, face: usize, across: [usize; 3]) {
        let edges = self.edges[face];
        let old = edges.map(|edge| self.borders.get(&edge).copied());
        let start = [2, 0, 1].into_iter().find(|&k| old[k].is_some());
        let start = start.expect("border face");
        let mut links = Vec::new();
        for i in [start, (start + 1) % 3, (start + 2) % 3] {
            let j = (i + 1) % 3;
            let incoming = old[i].map_or(edges[i], |border| border.prev);
            let outgoing = old[j].map_or(edges[j], |border| border.next);
            if incoming == edges[j] {
                self.free_vertices.push(self.faces[face][j]);
            } else {
                links.push((incoming, outgoing));
            }
        }
        for k in [(start + 1) % 3, (start + 2) % 3, start] {
            if old[k].is_some() {
                self.borders.remove(&edges[k]);
                self.free_edges.push(edges[k]);
            } else {
                let border = Border::alone(across[k], edges[k]);
                self.borders.insert(edges[k], border);
            }
        }
        for (incoming, outgoing) in links {
            self.link(incoming, outgoing);
        }
    }

    pub(super) fn edge_count(&self) -> usize {
        self.edge_count
    }

    pub(super) fn add_edge(&mut self) -> usize {
        self.free_edges.pop().unwrap_or_else(|| {
            self.edge_count += 1;
            self.edge_count - 1
        })
    }

    pub(super) fn link(&mut self, edge: usize, next: usize) {
        self.border(edge).next = next;
        self.border(next).prev = edge;
    }

    pub(super) fn border(&mut self, edge: usize) -> &mut Border {
        self.borders.get_mut(&edge).expect("border edge")
    }

    /// The face of a border edge and the corner where the face's side starts.
    pub(super) fn corner(&self, edge: usize) -> (usize, usize) {
        let face = self.borders[&edge].face;
        let corner = self.edges[face].iter().position(|&e| e == edge);
        (face, corner.expect("edge of its face"))
    }

    /// Source and target of a border halfedge.
    pub(super) fn ends(&self, edge: usize) -> (usize, usize) {
        let (face, corner) = self.corner(edge);
        (self.faces[face][(corner + 1) % 3], self.faces[face][corner])
    }

    pub(super) fn cycle(&self, start: usize) -> Vec<usize> {
        let mut cycle = vec![start];
        let mut edge = self.borders[&start].next;
        while edge != start {
            cycle.push(edge);
            edge = self.borders[&edge].next;
        }
        cycle
    }

    /// `extract_boundary_cycles`: the next edge not yet seen starts a loop.
    pub(super) fn cycles(&self) -> Vec<Vec<usize>> {
        let mut seen = std::collections::HashSet::new();
        let mut cycles = Vec::new();
        for &edge in self.borders.keys() {
            if !seen.contains(&edge) {
                let cycle = self.cycle(edge);
                seen.extend(cycle.iter().copied());
                cycles.push(cycle);
            }
        }
        cycles
    }
}

/// `Surface_mesh::add_vertex` (Surface_mesh.h:973-987).
pub(super) fn add_vertex<P>(points: &mut Vec<P>, free: &mut Vec<usize>, point: P) -> usize {
    if let Some(slot) = free.pop() {
        points[slot] = point;
        return slot;
    }
    points.push(point);
    points.len() - 1
}
