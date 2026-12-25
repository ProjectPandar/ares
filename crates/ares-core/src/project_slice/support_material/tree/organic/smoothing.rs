//! Active `TreeSupport3D.cpp::organic_smooth_branches_avoid_collisions`.

use std::collections::VecDeque;

use super::super::model_volumes::TreeModelVolumes;
use super::{TreeSettings, branch_mesh::BranchExtrusion, support_element::SupportElement};
use crate::{
    CancelToken, SliceError,
    geometry::{CoordinateScale, Point},
    project_slice::parameters::SlicingParameters,
};

mod cache;
mod constraints;
mod links;
mod movement;
mod spheres;

pub(super) use links::BranchLinks;

struct Smoothing<'a> {
    graph: &'a [VecDeque<SupportElement>],
    links: &'a BranchLinks,
    config: &'a TreeSettings,
    slicing: &'a SlicingParameters,
    scale: CoordinateScale,
}

#[derive(Clone, Copy)]
struct Sphere {
    link: usize,
    locked: bool,
    radius: f32,
    position: [f32; 3],
    previous: [f32; 3],
    min_z: f32,
    max_z: f32,
    layer_begin: u32,
    layer_end: u32,
}

pub(super) fn organic_smooth_branches_avoid_collisions(
    volumes: &TreeModelVolumes<'_>,
    extrusion: &BranchExtrusion<'_>,
    graph: &mut [VecDeque<SupportElement>],
    cancel: &CancelToken,
) -> Result<BranchLinks, SliceError> {
    let links = BranchLinks::new(graph);
    let spheres = {
        let context = Smoothing {
            graph,
            links: &links,
            config: extrusion.config,
            slicing: extrusion.slicing,
            scale: extrusion.scale,
        };
        let cache = context.collision_cache(volumes);
        let mut spheres = context.spheres(cache.len());
        for _ in 0..100 {
            if context.iteration(&mut spheres, &cache, cancel)? == 0 {
                break;
            }
        }
        spheres
    };
    for (link, sphere) in links.elements.iter().zip(spheres) {
        graph[link.layer][link.index].state.result_on_layer = Some(Point::new(
            (sphere.position[0] / extrusion.scale.factor() as f32) as i64,
            (sphere.position[1] / extrusion.scale.factor() as f32) as i64,
        ));
    }
    Ok(links)
}

impl Smoothing<'_> {
    fn iteration(
        &self,
        spheres: &mut [Sphere],
        cache: &[Option<crate::geometry::FloatLineDistanceTree>],
        cancel: &CancelToken,
    ) -> Result<usize, SliceError> {
        for sphere in spheres.iter_mut() {
            sphere.previous = sphere.position;
        }
        let snapshot: &[Sphere] = spheres;
        let updates = crate::parallel::par_range_map_try(snapshot.len(), cancel, |index| {
            let mut sphere = snapshot[index];
            let moved = !sphere.locked && self.move_sphere(&mut sphere, snapshot, cache);
            Ok((sphere, moved))
        })?;
        let mut moved = 0;
        for (slot, (sphere, sphere_moved)) in spheres.iter_mut().zip(updates) {
            *slot = sphere;
            moved += usize::from(sphere_moved);
        }
        Ok(moved)
    }

    fn element(&self, sphere: &Sphere) -> &SupportElement {
        let link = self.links.elements[sphere.link];
        &self.graph[link.layer][link.index]
    }
}
