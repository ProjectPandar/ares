mod connectivity;
mod nearby;
mod normals;
mod shared_vertices;
mod volume;

use crate::{Point3, Triangle};
pub(crate) use shared_vertices::index_vertices;

const OPEN_EDGE: usize = usize::MAX;

#[derive(Clone, Copy)]
pub(super) struct Facet {
    pub(super) normal: [f32; 3],
    pub(super) vertices: [Point3; 3],
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Neighbors {
    facet: [usize; 3],
    vnot: [usize; 3],
}

pub(super) fn into_triangles(mut facets: Vec<Facet>) -> (Vec<Triangle>, Option<f32>) {
    let removed = remove_repeated_corners(&mut facets);
    let neighbors = if removed.is_empty() {
        connectivity::repair_neighbors(&mut facets)
    } else if facets.is_empty() {
        None
    } else {
        connectivity::exact_neighbors(&facets)
    };
    let volume = if let Some(neighbors) = neighbors {
        Some(finish_repair(&mut facets, neighbors))
    } else {
        // Undo the swaps, preserving the original input outside closed repair.
        for (slot, mut facet) in removed.into_iter().rev() {
            if let Some(replacement) = facets.get_mut(slot) {
                std::mem::swap(replacement, &mut facet);
            }
            facets.push(facet);
        }
        None
    };
    (triangles(facets), volume)
}

fn remove_repeated_corners(facets: &mut Vec<Facet>) -> Vec<(usize, Facet)> {
    let mut removed = Vec::new();
    let mut slot = 0;
    // ADMesh connect.cpp:441–454 checks the replacement at this same slot.
    while let Some(facet) = facets.get(slot) {
        if repeated_corner(&facet.vertices) {
            removed.push((slot, facets.swap_remove(slot)));
        } else {
            slot += 1;
        }
    }
    removed
}

fn repeated_corner(&[a, b, c]: &[Point3; 3]) -> bool {
    a == b || b == c || c == a
}

pub(super) fn into_closed_triangles(mut facets: Vec<Facet>) -> Option<(Vec<Triangle>, f32)> {
    let neighbors = connectivity::closed_neighbors(&mut facets)?;
    let volume = finish_repair(&mut facets, neighbors);
    Some((triangles(facets), volume))
}

fn finish_repair(facets: &mut [Facet], mut neighbors: Vec<Neighbors>) -> f32 {
    normals::fix_directions(facets, &mut neighbors);
    for facet in facets.iter_mut() {
        normals::check_normal(facet, true);
    }
    let volume = volume::calculate(facets);
    if volume < 0.0 {
        for index in 0..facets.len() {
            normals::reverse_facet(facets, &mut neighbors, index);
            facets[index].normal = normals::calculate(&facets[index]);
        }
    }
    volume.abs()
}

fn triangles(facets: Vec<Facet>) -> Vec<Triangle> {
    facets
        .into_iter()
        .map(|facet| Triangle::new(facet.vertices))
        .collect()
}
