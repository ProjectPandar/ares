//! CGAL `PMP::remove_degenerate_faces` for the repair mesh
//! (`MeshRepair.cpp:1061,1066`): collinear or repeated-vertex faces on
//! a border are dropped, an all-degenerate mesh is cleared, an
//! isolated interior degenerate face is flipped across its longest
//! edge, and connected degenerate strips are collapsed
//! (`repair_degeneracies.h:2018-2825`).
//!
//! The degree-3 vertices of a cap (`:2183-2216`) stay: CGAL compares the
//! optional halfedge of `is_border` with a null one, which is never equal.

mod euler;
mod mesh;
mod strip;

use std::collections::{BTreeSet, HashSet};

use super::self_intersection::exact_distance::exact_collinear_f64;
use super::{Face, surface::Surface};

fn degenerate(vertices: &[[f64; 3]], [a, b, c]: Face) -> bool {
    if a == b || b == c || a == c {
        return true;
    }
    let [p, q, r] = [a, b, c].map(|i| vertices[i]);
    exact_collinear_f64(p, q, r)
}

/// Apply the removal in place.
pub(super) fn remove(
    vertices: &[[f64; 3]],
    surface: &mut Surface,
    provenance: &mut Vec<Vec<usize>>,
) {
    let faces = surface.faces.iter().enumerate();
    let mut candidates: BTreeSet<usize> = faces
        .filter_map(|(slot, &face)| degenerate(vertices, face).then_some(slot))
        .collect();
    if candidates.is_empty() {
        return;
    }
    if candidates.len() == surface.faces.len() {
        *surface = Surface::default();
        provenance.clear();
        return;
    }
    let dropped = remove_border_faces(vertices, surface, &mut candidates);
    let (mut repaired, kept) = if candidates.is_empty() {
        let gone: HashSet<_> = dropped.into_iter().collect();
        let slots = (0..surface.faces.len()).filter(|slot| !gone.contains(slot));
        let kept: Vec<_> = slots.map(Some).collect();
        let (faces, edges) = kept
            .iter()
            .flatten()
            .map(|&slot| (surface.faces[slot], surface.edges[slot]))
            .collect();
        let next = |edge: usize| surface.borders[&edge].next;
        (Surface::with_links(faces, edges, next), kept)
    } else {
        let mut mesh = mesh::Mesh::from_surface(vertices, surface, &dropped);
        strip::process(&mut mesh, &mut candidates);
        mesh.into_surface()
    };
    repaired.free_vertices = std::mem::take(&mut surface.free_vertices);
    *surface = repaired;
    *provenance = kept
        .into_iter()
        .map(|source| source.map_or_else(Vec::new, |slot| provenance[slot].clone()))
        .collect();
}

/// Remove the degenerate faces on a border, then those they expose
/// (repair_degeneracies.h:2116-2163). Returns the freed slots in order.
fn remove_border_faces(
    vertices: &[[f64; 3]],
    surface: &mut Surface,
    candidates: &mut BTreeSet<usize>,
) -> Vec<usize> {
    let mut sides = vec![[usize::MAX; 2]; surface.edge_count()];
    for (face, edges) in surface.edges.iter().enumerate() {
        for &edge in edges {
            let [_, second] = sides[edge];
            sides[edge] = [second, face];
        }
    }
    let on_border = |slot: &usize| {
        let mut edges = surface.edges[*slot].iter();
        edges.any(|edge| surface.borders.contains_key(edge))
    };
    let mut queue: BTreeSet<usize> = candidates.iter().copied().filter(on_border).collect();
    let mut dropped = Vec::new();
    while let Some(face) = queue.pop_first() {
        candidates.remove(&face);
        let across = surface.edges[face].map(|edge| {
            let [a, b] = sides[edge];
            if a == face { b } else { a }
        });
        for (edge, other) in surface.edges[face].into_iter().zip(across) {
            if !surface.borders.contains_key(&edge) && degenerate(vertices, surface.faces[other]) {
                candidates.insert(other);
                queue.insert(other);
            }
        }
        surface.remove_face(face, across);
        dropped.push(face);
    }
    dropped
}
