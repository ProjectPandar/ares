//! `its_face_neighbors` (`MeshSplitImpl.hpp:233-281`) and the `SurfaceMesh`
//! halfedge walk (`SurfaceMesh.hpp:36-155`) for Measure's plane borders.

pub const NO_NEIGHBOR: u32 = u32::MAX;

fn find_edge_neighbor(
    (face_idx, tri, edge_index): (usize, [u32; 3], usize),
    triangles: &[[u32; 3]],
    vertex_faces: &[Vec<u32>],
    neighbors: &[[u32; 3]],
) -> Option<(u32, usize)> {
    let next = (edge_index + 1) % 3;
    let edge0 = tri[edge_index];
    let edge1 = tri[next];
    let faces = vertex_faces.get(edge0 as usize)?;
    for &other in faces {
        if other <= face_idx as u32 {
            continue;
        }
        let other_tri = &triangles[other as usize];
        let Some(vertex_index) = other_tri.iter().position(|&v| v == edge1) else {
            continue;
        };
        if edge0 != other_tri[(vertex_index + 1) % 3] {
            continue;
        }
        if neighbors[other as usize][vertex_index] != NO_NEIGHBOR {
            continue;
        }
        return Some((other, vertex_index));
    }
    None
}

/// `create_face_neighbors_index`: for every face edge, the face sharing that
/// edge with the opposite orientation. Compact u32 table (12 B/face).
pub fn build_face_neighbors(vertex_count: usize, triangles: &[[u32; 3]]) -> Vec<[u32; 3]> {
    let mut vertex_faces: Vec<Vec<u32>> = vec![Vec::new(); vertex_count];
    for (face_idx, tri) in triangles.iter().enumerate() {
        for &v in tri {
            if (v as usize) < vertex_faces.len() {
                vertex_faces[v as usize].push(face_idx as u32);
            }
        }
    }
    let mut neighbors = vec![[NO_NEIGHBOR; 3]; triangles.len()];
    for (face_idx, &tri) in triangles.iter().enumerate() {
        for edge_index in 0..3 {
            if neighbors[face_idx][edge_index] != NO_NEIGHBOR {
                continue;
            }
            let paired = find_edge_neighbor(
                (face_idx, tri, edge_index),
                triangles,
                &vertex_faces,
                &neighbors,
            );
            let Some((other, vertex_index)) = paired else {
                continue;
            };
            neighbors[face_idx][edge_index] = other;
            neighbors[other as usize][vertex_index] = face_idx as u32;
        }
    }
    neighbors
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct Halfedge {
    pub face: u32,
    pub side: u8,
}

impl Halfedge {
    pub fn new(face: u32, side: u8) -> Self {
        Self { face, side }
    }
    pub fn next(self) -> Self {
        Self {
            face: self.face,
            side: (self.side + 1) % 3,
        }
    }
}

pub struct Topology<'a> {
    pub vertices: &'a [crate::Point3d],
    pub triangles: &'a [[u32; 3]],
    pub neighbors: Vec<[u32; 3]>,
}

impl Topology<'_> {
    pub fn source(&self, h: Halfedge) -> u32 {
        self.triangles[h.face as usize][h.side as usize]
    }
    pub fn target(&self, h: Halfedge) -> u32 {
        self.triangles[h.face as usize][((h.side as usize) + 1) % 3]
    }
    pub fn opposite(&self, h: Halfedge) -> Option<Halfedge> {
        let neighbor = self.neighbors[h.face as usize][h.side as usize];
        if neighbor == NO_NEIGHBOR {
            return None;
        }
        let source = self.source(h);
        let target = self.target(h);
        for side in 0..3_u8 {
            let candidate = Halfedge::new(neighbor, side);
            if self.source(candidate) == target {
                debug_assert_eq!(self.target(candidate), source);
                return Some(candidate);
            }
        }
        None
    }
    pub fn next_around_target(&self, h: Halfedge) -> Option<Halfedge> {
        self.opposite(h.next())
    }
    pub fn position_in_plane(&self, facets: &[u32], face: u32) -> Option<usize> {
        facets.binary_search(&face).ok()
    }
    pub fn point(&self, vertex: u32) -> super::types::Vec3 {
        let p = self.vertices[vertex as usize];
        super::types::Vec3::new(
            f64::from(p.x as f32),
            f64::from(p.y as f32),
            f64::from(p.z as f32),
        )
    }
}

fn advance_around_target(
    topology: &Topology<'_>,
    mut he: Halfedge,
    he_orig: Halfedge,
    face_to_plane: &[u32],
    plane_index: u32,
) -> Option<Halfedge> {
    he = topology.next_around_target(he)?;
    let mut he_seen: Vec<Halfedge> = Vec::with_capacity(10);
    while face_to_plane[he.face as usize] == plane_index && he != he_orig {
        he_seen.push(he);
        he = topology.next_around_target(he)?;
        if he_seen.contains(&he) {
            return None;
        }
    }
    topology.opposite(he)
}

fn walk_border(
    (topology, facets, face_to_plane, plane_index): (&Topology<'_>, &[u32], &[u32], u32),
    he_start: Halfedge,
    visited: &mut [[bool; 3]],
    out: &mut Vec<super::types::Vec3>,
) -> bool {
    let start = out.len();
    out.push(topology.point(topology.source(he_start)));
    let Some(pos) = topology.position_in_plane(facets, he_start.face) else {
        out.truncate(start);
        return false;
    };
    visited[pos][he_start.side as usize] = true;
    let mut he = he_start;
    loop {
        let Some(next) = advance_around_target(topology, he, he, face_to_plane, plane_index) else {
            out.truncate(start);
            return false;
        };
        he = next;
        let Some(pos) = topology.position_in_plane(facets, he.face) else {
            out.truncate(start);
            return false;
        };
        if visited[pos][he.side as usize] && he != he_start {
            out.truncate(start + 1);
            break;
        }
        visited[pos][he.side as usize] = true;
        out.push(topology.point(topology.source(he)));
        if out.len() - start > 3 * facets.len() + 1 {
            out.truncate(start);
            return false;
        }
        if he == he_start {
            break;
        }
    }
    if out.len() - start == 1 {
        out.truncate(start);
        return true;
    }
    debug_assert_eq!(out[start], *out.last().unwrap());
    out.pop();
    true
}

/// Walk one plane's borders, appending border points and offsets flat.
/// Returns `false` when upstream takes `PLANE_FAILURE` (borders cleared for the whole plane).
pub fn plane_borders(
    (topology, facets, face_to_plane, plane_index): (&Topology<'_>, &[u32], &[u32], u32),
    visited: &mut Vec<[bool; 3]>,
    (points, offsets): (&mut Vec<super::types::Vec3>, &mut Vec<u32>),
) -> bool {
    let points_start = points.len();
    let offsets_start = offsets.len();
    visited.clear();
    visited.resize(facets.len(), [false; 3]);
    for (face_id, &facet) in facets.iter().enumerate() {
        for edge_id in 0..3_usize {
            let neighbor = topology.neighbors[facet as usize][edge_id];
            if neighbor == NO_NEIGHBOR {
                points.truncate(points_start);
                offsets.truncate(offsets_start);
                return false;
            }
            if visited[face_id][edge_id] || face_to_plane[neighbor as usize] == plane_index {
                visited[face_id][edge_id] = true;
                continue;
            }
            let mut he = Halfedge::new(facet, edge_id as u8);
            while he.side as usize != edge_id {
                he = he.next();
            }
            let before = points.len();
            if !walk_border(
                (topology, facets, face_to_plane, plane_index),
                he,
                visited,
                points,
            ) {
                points.truncate(points_start);
                offsets.truncate(offsets_start);
                return false;
            }
            if points.len() > before {
                offsets.push(points.len() as u32);
            }
        }
    }
    true
}
