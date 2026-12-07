mod connectivity;
mod nearby;
mod normals;
mod shared_vertices;
mod volume;

use crate::{Point3, Triangle};
use connectivity::ImportTopology;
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
        connectivity::exact_neighbors(&facets).map(ImportTopology::Closed)
    };
    let volume = match neighbors {
        Some(ImportTopology::Closed(links)) => Some(finish_repair(&mut facets, links)),
        Some(ImportTopology::Open {
            mut candidate,
            mut links,
        }) => {
            // Do not publish an open candidate that needs whole-mesh reversal.
            if orient_facets(&mut candidate, &mut links) >= 0.0 {
                facets = candidate;
            }
            None
        }
        None => {
            restore_removed_facets(&mut facets, removed);
            None
        }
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

// Undo the swaps, preserving the original input outside the repair domain.
fn restore_removed_facets(facets: &mut Vec<Facet>, removed: Vec<(usize, Facet)>) {
    for (slot, mut facet) in removed.into_iter().rev() {
        if let Some(replacement) = facets.get_mut(slot) {
            std::mem::swap(replacement, &mut facet);
        }
        facets.push(facet);
    }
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
    let volume = orient_facets(facets, &mut neighbors);
    if volume < 0.0 {
        for index in 0..facets.len() {
            normals::reverse_facet(facets, &mut neighbors, index);
            facets[index].normal = normals::calculate(&facets[index]);
        }
    }
    volume.abs()
}

fn orient_facets(facets: &mut [Facet], neighbors: &mut [Neighbors]) -> f32 {
    normals::fix_directions(facets, neighbors);
    for facet in facets.iter_mut() {
        normals::check_normal(facet, true);
    }
    volume::calculate(facets)
}

fn triangles(facets: Vec<Facet>) -> Vec<Triangle> {
    facets
        .into_iter()
        .map(|facet| Triangle::new(facet.vertices))
        .collect()
}
