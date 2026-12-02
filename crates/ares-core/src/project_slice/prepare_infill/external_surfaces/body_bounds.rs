//! Adjacent-layer island connectivity and fill bounds (ConnectedBodies.cpp and Fill.cpp).

use crate::{
    CancelToken, ProjectObject, ProjectVolumeType, SliceError,
    geometry::{BoundingBox, ExPolygon, intersection_ex},
    mesh_slicer::index_mesh_edges,
    project_slice::{
        fill_entities::geometry_error,
        perimeters::classic::traversal::types::PostClassicTraversalPrintObject,
    },
};

pub(super) struct BodyBounds {
    layers: Vec<Vec<(BoundingBox, usize)>>,
    bodies: Vec<BoundingBox>,
}

#[derive(Clone, Copy)]
pub(in crate::project_slice) struct LayerBodyBounds<'a> {
    slices: &'a [ExPolygon],
    islands: &'a [(BoundingBox, usize)],
    bodies: &'a [BoundingBox],
}

impl BodyBounds {
    pub(super) fn prepare(
        object: &ProjectObject,
        traversal: &PostClassicTraversalPrintObject,
        cancel: &CancelToken,
    ) -> Result<Option<Self>, SliceError> {
        if !splittable(object)? {
            return Ok(None);
        }
        let slices = (0..traversal.physical_layers().len())
            .map(|index| traversal.slices(index).unwrap_or_default())
            .collect::<Vec<_>>();
        let mut first = vec![0];
        let mut layers = Vec::with_capacity(slices.len());
        for layer in &slices {
            let boxes = layer
                .iter()
                .map(|island| (BoundingBox::from_expolygon(island).unwrap(), 0))
                .collect::<Vec<_>>();
            first.push(first.last().unwrap() + boxes.len());
            layers.push(boxes);
        }
        let mut parent = (0..*first.last().unwrap()).collect::<Vec<_>>();
        for (lower, pair) in layers.windows(2).enumerate() {
            cancel.check()?;
            let upper = lower + 1;
            for (a, &(a_box, _)) in pair[0].iter().enumerate() {
                let mut a_root = root(&mut parent, first[lower] + a);
                for (b, &(b_box, _)) in pair[1].iter().enumerate() {
                    if !a_box.overlap(b_box) {
                        continue;
                    }
                    let b_root = root(&mut parent, first[upper] + b);
                    if a_root != b_root
                        && !intersection_ex(
                            std::slice::from_ref(&slices[lower][a]),
                            std::slice::from_ref(&slices[upper][b]),
                        )
                        .map_err(geometry_error)?
                        .is_empty()
                    {
                        parent[a_root] = b_root;
                        a_root = b_root;
                    }
                }
            }
        }
        let mut body_ids = vec![None; parent.len()];
        let mut bodies = Vec::new();
        for (layer_index, layer) in layers.iter_mut().enumerate() {
            for (island, (bounds, body)) in layer.iter_mut().enumerate() {
                *body = *body_ids[root(&mut parent, first[layer_index] + island)]
                    .get_or_insert_with(|| {
                        bodies.push(*bounds);
                        bodies.len() - 1
                    });
                bodies[*body].merge_point(bounds.min());
                bodies[*body].merge_point(bounds.max());
            }
        }
        Ok(Some(Self { layers, bodies }))
    }

    pub(super) fn layer<'a>(
        body_bounds: Option<&'a Self>,
        index: usize,
        slices: &'a [ExPolygon],
    ) -> LayerBodyBounds<'a> {
        match body_bounds {
            Some(bounds) => LayerBodyBounds {
                slices,
                islands: &bounds.layers[index],
                bodies: &bounds.bodies,
            },
            None => LayerBodyBounds {
                slices: &[],
                islands: &[],
                bodies: &[],
            },
        }
    }
}

impl LayerBodyBounds<'_> {
    pub(in crate::project_slice) fn for_surface(
        self,
        surface: &ExPolygon,
        fallback: BoundingBox,
    ) -> Result<BoundingBox, SliceError> {
        if self.islands.is_empty() {
            return Ok(fallback);
        }
        let surface_box = BoundingBox::from_expolygon(surface).unwrap();
        let mut best = 0.0;
        let mut bounds = fallback;
        for (island, &(island_box, body)) in self.slices.iter().zip(self.islands) {
            if island_box.overlap(surface_box) {
                let overlap =
                    intersection_ex(std::slice::from_ref(island), std::slice::from_ref(surface))
                        .map_err(geometry_error)?
                        .iter()
                        .map(ExPolygon::area)
                        .sum::<f64>();
                if overlap > best {
                    best = overlap;
                    bounds = self.bodies[body];
                }
            }
        }
        Ok(bounds)
    }
}

fn root(parent: &mut [usize], mut id: usize) -> usize {
    while parent[id] != id {
        parent[id] = parent[parent[id]];
        id = parent[id];
    }
    id
}

// PrintObject.cpp:756–767 and MeshSplitImpl.hpp::its_is_splittable.
fn splittable(object: &ProjectObject) -> Result<bool, SliceError> {
    let mut parts = object
        .volumes()
        .iter()
        .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart);
    let Some(part) = parts.next() else {
        return Ok(false);
    };
    if parts.next().is_some() {
        return Ok(true);
    }
    let triangles = part.mesh().triangles();
    if triangles.len() <= 1 {
        return Ok(false);
    }
    let neighbors = index_mesh_edges(triangles)?.build_face_neighbors();
    let mut visited = vec![false; triangles.len()];
    let mut stack = vec![0];
    visited[0] = true;
    while let Some(face) = stack.pop() {
        for neighbor in neighbors[face].into_iter().flatten() {
            if !std::mem::replace(&mut visited[neighbor], true) {
                stack.push(neighbor);
            }
        }
    }
    Ok(visited.contains(&false))
}
