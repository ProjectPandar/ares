//! `connected_bodies` (`ConnectedBodies.cpp:40-118`, `ConnectedBodies.hpp:21-23`).

use crate::SliceError;
use crate::geometry::{
    BoundingBox, ExPolygon, Point, clip_clipper_expolygons_with_subject_bbox,
    intersection_polygons_paths,
};

fn geometry_error(_: crate::geometry::ClipperError) -> SliceError {
    SliceError::InvalidInput(
        "connected bodies geometry is outside the supported Clipper range".to_owned(),
    )
}

fn islands_overlap(
    a: &ExPolygon,
    a_box: BoundingBox,
    b: &ExPolygon,
    b_box: BoundingBox,
) -> Result<bool, SliceError> {
    let bounds = BoundingBox::new(
        Point::new(
            a_box.min().x().max(b_box.min().x()),
            a_box.min().y().max(b_box.min().y()),
        ),
        Point::new(
            a_box.max().x().min(b_box.max().x()),
            a_box.max().y().min(b_box.max().y()),
        ),
    );
    let a_clipped = clip_clipper_expolygons_with_subject_bbox(std::slice::from_ref(a), bounds);
    if a_clipped.is_empty() {
        return Ok(false);
    }
    let b_clipped = clip_clipper_expolygons_with_subject_bbox(std::slice::from_ref(b), bounds);
    if b_clipped.is_empty() {
        return Ok(false);
    }
    Ok(!intersection_polygons_paths(&a_clipped, &b_clipped)
        .map_err(geometry_error)?
        .is_empty())
}

fn root(parent: &mut [usize], mut index: usize) -> usize {
    while parent[index] != index {
        parent[index] = parent[parent[index]];
        index = parent[index];
    }
    index
}

pub(super) fn connected_bodies(
    layers: &[&[ExPolygon]],
) -> Result<(Vec<Vec<usize>>, usize), SliceError> {
    let mut first = Vec::with_capacity(layers.len() + 1);
    first.push(0);
    for layer in layers {
        first.push(first.last().copied().unwrap_or(0) + layer.len());
    }
    let boxes: Vec<Vec<BoundingBox>> = layers
        .iter()
        .map(|layer| {
            layer
                .iter()
                .map(|island| {
                    BoundingBox::from_expolygon(island)
                        .unwrap_or_else(|| BoundingBox::new(Point::new(0, 0), Point::new(0, 0)))
                })
                .collect()
        })
        .collect();
    let mut links = Vec::<(usize, usize)>::new();
    for layer in 0..layers.len().saturating_sub(1) {
        let lower = boxes[layer].len();
        let upper = boxes[layer + 1].len();
        if lower == 0 || upper == 0 {
            continue;
        }
        let mut parent: Vec<usize> = (0..lower + upper).collect();
        for a in 0..lower {
            for b in 0..upper {
                if !boxes[layer][a].overlap(boxes[layer + 1][b])
                    || root(&mut parent, a) == root(&mut parent, lower + b)
                {
                    continue;
                }
                if islands_overlap(
                    &layers[layer][a],
                    boxes[layer][a],
                    &layers[layer + 1][b],
                    boxes[layer + 1][b],
                )? {
                    let root_a = root(&mut parent, a);
                    let root_b = root(&mut parent, lower + b);
                    parent[root_a] = root_b;
                    links.push((first[layer] + a, first[layer + 1] + b));
                }
            }
        }
    }
    let total = first.last().copied().unwrap_or(0);
    let mut parent: Vec<usize> = (0..total).collect();
    for (a, b) in links {
        let root_a = root(&mut parent, a);
        let root_b = root(&mut parent, b);
        parent[root_a] = root_b;
    }
    let mut bodies = vec![usize::MAX; total];
    let mut count = 0;
    let mut out = Vec::with_capacity(layers.len());
    for layer in 0..layers.len() {
        let mut ids = Vec::with_capacity(layers[layer].len());
        for island in 0..layers[layer].len() {
            let index = first[layer] + island;
            let root_index = root(&mut parent, index);
            if bodies[root_index] == usize::MAX {
                bodies[root_index] = count;
                count += 1;
            }
            ids.push(bodies[root_index]);
        }
        out.push(ids);
    }
    Ok((out, count))
}
