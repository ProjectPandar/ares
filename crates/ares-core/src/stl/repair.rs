mod connectivity;
mod normals;
mod shared_vertices;
mod volume;

use crate::{Point3, Triangle};
pub(crate) use shared_vertices::index_vertices;

const OPEN_EDGE: usize = usize::MAX;

pub(super) struct Facet {
    pub(super) normal: [f32; 3],
    pub(super) vertices: [Point3; 3],
}

#[derive(Clone, Copy)]
struct Neighbors {
    facet: [usize; 3],
    vnot: [usize; 3],
}

pub(super) fn into_triangles(mut facets: Vec<Facet>) -> (Vec<Triangle>, Option<f32>) {
    let volume = connectivity::repair_neighbors(&mut facets).map(|n| fix_exact(&mut facets, n));
    (triangles(facets), volume)
}

pub(super) fn into_closed_triangles(mut facets: Vec<Facet>) -> Option<(Vec<Triangle>, f32)> {
    let neighbors = connectivity::exact_neighbors(&facets)?;
    let volume = fix_exact(&mut facets, neighbors);
    Some((triangles(facets), volume))
}

fn fix_exact(facets: &mut [Facet], mut neighbors: Vec<Neighbors>) -> f32 {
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
