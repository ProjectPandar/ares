mod connectivity;
mod nearby;
mod normals;
mod shared_vertices;
mod volume;

use crate::{Point3, SliceError, Triangle};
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

pub(super) fn into_triangles(
    mut facets: Vec<Facet>,
) -> Result<(Vec<Triangle>, Option<f32>), SliceError> {
    let had_removed = remove_repeated_corners(&mut facets);
    // ADMesh connect.cpp:441-454 removes repeated-corner facets unconditionally.
    let neighbors = if had_removed && !facets.is_empty() {
        match connectivity::exact_neighbors(&facets) {
            Some(links) => Some(ImportTopology::Closed(links)),
            None => connectivity::repair_neighbors(&mut facets),
        }
    } else if had_removed {
        None
    } else {
        connectivity::repair_neighbors(&mut facets)
    };
    let volume = match neighbors {
        Some(ImportTopology::Closed(links)) => Some(finish_repair(&mut facets, links)),
        Some(ImportTopology::Open {
            mut candidate,
            links,
        }) => {
            // Use the signed volume for orientation, not as a solid volume.
            if finish_repair(&mut candidate, links).is_nan() {
                if had_removed {
                    return Err(degenerate_remainder_error(facets.len()));
                }
            } else {
                facets = candidate;
            }
            None
        }
        None if had_removed => return Err(degenerate_remainder_error(facets.len())),
        None => None,
    };
    Ok((triangles(facets), volume))
}

fn degenerate_remainder_error(remaining: usize) -> SliceError {
    SliceError::InvalidInput(format!(
        "degenerate facet: repeated-corner facet removed on import but the remaining {remaining} facet(s) are outside the supported repair domain"
    ))
}

fn remove_repeated_corners(facets: &mut Vec<Facet>) -> bool {
    let mut removed = false;
    let mut slot = 0;
    // ADMesh connect.cpp:441–454 checks the replacement at this same slot.
    while let Some(facet) = facets.get(slot) {
        if repeated_corner(&facet.vertices) {
            facets.swap_remove(slot);
            removed = true;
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
    // connect.cpp:441-456 removes repeated-corner facets before neighbor hashing.
    remove_repeated_corners(&mut facets);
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
