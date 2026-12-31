//! `connected_bodies` (`ConnectedBodies.cpp:40-118`, `ConnectedBodies.hpp:21-23`).

use super::island::extents;
use crate::geometry::{
    BoundingBox, ExPolygon, Point, clip_clipper_expolygons_with_subject_bbox,
    intersection_polygons_paths,
};
use crate::parallel::par_range_map_try;
use crate::{CancelToken, SliceError};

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

struct Active {
    items: Vec<usize>,
    positions: Vec<usize>,
}

impl Active {
    fn new(len: usize) -> Self {
        Self {
            items: Vec::new(),
            positions: vec![usize::MAX; len],
        }
    }

    fn insert(&mut self, index: usize) {
        self.positions[index] = self.items.len();
        self.items.push(index);
    }

    fn remove(&mut self, index: usize) {
        let position = self.positions[index];
        if position == usize::MAX {
            return;
        }
        let last = self.items.pop().expect("active index has a position");
        if position < self.items.len() {
            self.items[position] = last;
            self.positions[last] = position;
        }
        self.positions[index] = usize::MAX;
    }
}

#[derive(Clone, Copy)]
struct Event {
    x: i64,
    end: bool,
    side: u8,
    index: usize,
}

struct Linker<'a> {
    layers: &'a [&'a [ExPolygon]],
    boxes: &'a [Vec<BoundingBox>],
    first: &'a [usize],
    a_layer: usize,
    b_layer: usize,
    parent: Vec<usize>,
    links: Vec<(usize, usize)>,
}

impl Linker<'_> {
    fn link(&mut self, a: usize, b: usize) -> Result<(), SliceError> {
        let a_box = self.boxes[self.a_layer][a];
        let b_box = self.boxes[self.b_layer][b];
        if !a_box.overlap(b_box) {
            return Ok(());
        }
        let a_root = root(&mut self.parent, a);
        let b_root = root(&mut self.parent, self.boxes[self.a_layer].len() + b);
        if a_root == b_root {
            return Ok(());
        }
        if islands_overlap(
            &self.layers[self.a_layer][a],
            a_box,
            &self.layers[self.b_layer][b],
            b_box,
        )? {
            self.parent[a_root] = b_root;
            self.links
                .push((self.first[self.a_layer] + a, self.first[self.b_layer] + b));
        }
        Ok(())
    }
}

fn layer_links(
    layers: &[&[ExPolygon]],
    boxes: &[Vec<BoundingBox>],
    first: &[usize],
    l: usize,
) -> Result<Vec<(usize, usize)>, SliceError> {
    let (a_layer, b_layer) = if layers[l].len() < layers[l + 1].len() {
        (l + 1, l)
    } else {
        (l, l + 1)
    };
    let a_count = boxes[a_layer].len();
    let b_count = boxes[b_layer].len();
    if a_count == 0 || b_count == 0 {
        return Ok(Vec::new());
    }
    let mut events = Vec::with_capacity(2 * (a_count + b_count));
    for (side, layer) in [a_layer, b_layer].into_iter().enumerate() {
        for (index, bbox) in boxes[layer].iter().enumerate() {
            events.push(Event {
                x: bbox.min().x(),
                end: false,
                side: side as u8,
                index,
            });
            events.push(Event {
                x: bbox.max().x(),
                end: true,
                side: side as u8,
                index,
            });
        }
    }
    events.sort_unstable_by_key(|event| (event.x, event.end));
    let mut active = [Active::new(a_count), Active::new(b_count)];
    let mut linker = Linker {
        layers,
        boxes,
        first,
        a_layer,
        b_layer,
        parent: (0..a_count + b_count).collect(),
        links: Vec::new(),
    };
    for event in events {
        if event.end {
            active[event.side as usize].remove(event.index);
            continue;
        }
        if event.side == 0 {
            let a = event.index;
            for &b in &active[1].items {
                linker.link(a, b)?;
            }
            active[0].insert(a);
        } else {
            let b = event.index;
            for &a in &active[0].items {
                linker.link(a, b)?;
            }
            active[1].insert(b);
        }
    }
    Ok(linker.links)
}

pub(crate) fn connected_bodies(
    layers: &[&[ExPolygon]],
) -> Result<(Vec<Vec<usize>>, usize), SliceError> {
    let mut first = Vec::with_capacity(layers.len() + 1);
    first.push(0);
    for layer in layers {
        first.push(first.last().copied().unwrap_or(0) + layer.len());
    }
    let cancel = CancelToken::new();
    let boxes = par_range_map_try(layers.len(), &cancel, |layer| {
        Ok(layers[layer].iter().map(extents).collect::<Vec<_>>())
    })?;
    let links = par_range_map_try(layers.len().saturating_sub(1), &cancel, |l| {
        layer_links(layers, &boxes, &first, l)
    })?;
    let total = first.last().copied().unwrap_or(0);
    let mut parent: Vec<usize> = (0..total).collect();
    for pairs in &links {
        for &(a, b) in pairs {
            let a_root = root(&mut parent, a);
            let b_root = root(&mut parent, b);
            parent[a_root] = b_root;
        }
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
