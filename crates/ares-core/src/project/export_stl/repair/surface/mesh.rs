//! The halfedge mesh of a unit. Slots keep their numbers.

use super::super::remesh::mesh::{Mesh, NULL};
use super::Surface;

impl Surface {
    /// `Mesh::origins` holds the index of each face in `faces`.
    pub(in super::super) fn to_mesh(&self, points: Vec<[f64; 3]>) -> Mesh {
        let mut mesh = Mesh::new();
        for point in points {
            let v = mesh.add_vertex();
            mesh.set_point(v, point);
        }
        for _ in 0..self.edge_count {
            mesh.add_edge();
        }
        for _ in 0..self.faces.len() {
            mesh.add_face_slot();
        }
        for (f, (&[a, b, c], &[ab, bc, ca])) in self.faces.iter().zip(&self.edges).enumerate() {
            let sides = [(ab, a, b), (bc, b, c), (ca, c, a)].map(|(edge, from, to)| {
                let h = take_side(&mut mesh, edge, from, to);
                mesh.set_face(h, f);
                h
            });
            for i in 0..3 {
                mesh.set_next(sides[i], sides[(i + 1) % 3]);
                mesh.set_vertex_halfedge_of_target(sides[i]);
            }
            mesh.set_face_anchor(f, sides[2]);
            mesh.origins[f] = f;
        }
        for (&edge, border) in &self.borders {
            let h = outer(&mesh, edge);
            mesh.set_next(h, outer(&mesh, border.next));
            mesh.set_vertex_halfedge_of_target(h);
        }
        for &edge in &self.free_edges {
            mesh.remove_edge(2 * edge);
        }
        for &v in &self.free_vertices {
            mesh.remove_vertex(v);
        }
        mesh
    }
}

/// The halfedge of `edge` for one more face. The first use takes the even one.
fn take_side(mesh: &mut Mesh, edge: usize, from: usize, to: usize) -> usize {
    let h = 2 * edge;
    if mesh.target(h) != NULL {
        return h ^ 1;
    }
    mesh.set_target(h, to);
    mesh.set_target(h ^ 1, from);
    h
}

/// The side of a border edge without a face.
fn outer(mesh: &Mesh, edge: usize) -> usize {
    2 * edge + usize::from(!mesh.is_border(2 * edge))
}
