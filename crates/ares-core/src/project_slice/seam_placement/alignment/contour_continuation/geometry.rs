// SeamContour.cpp anonymous geometry helpers and material/boundary predicates.
use super::{Contour, Resolver};

pub(super) struct Foot {
    pub(super) point: [f64; 2],
    pub(super) distance: f64,
}

pub(super) struct SmallNormals {
    inline: [[f64; 2]; 4],
    len: usize,
    spill: Vec<[f64; 2]>,
}

impl SmallNormals {
    pub(super) fn new() -> Self {
        Self {
            inline: [[0.0; 2]; 4],
            len: 0,
            spill: Vec::new(),
        }
    }

    #[inline]
    pub(super) fn push(&mut self, normal: [f64; 2]) {
        if self.spill.is_empty() {
            if self.len < 4 {
                self.inline[self.len] = normal;
                self.len += 1;
                return;
            }
            self.spill.reserve(8);
            self.spill.extend_from_slice(&self.inline);
        }
        self.spill.push(normal);
    }

    #[inline]
    pub(super) fn as_slice(&self) -> &[[f64; 2]] {
        if self.spill.is_empty() {
            &self.inline[..self.len]
        } else {
            &self.spill
        }
    }
}

#[inline]
pub(super) fn sub(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    [a[0] - b[0], a[1] - b[1]]
}

#[inline]
pub(super) fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

#[inline]
pub(super) fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    let delta = sub(a, b);
    dot(delta, delta).sqrt()
}

#[inline]
pub(super) fn box_distance(contour: &Contour, point: [f64; 2]) -> f64 {
    let dx = (contour.min[0] - point[0])
        .max(0.0)
        .max(point[0] - contour.max[0]);
    let dy = (contour.min[1] - point[1])
        .max(0.0)
        .max(point[1] - contour.max[1]);
    (dx * dx + dy * dy).sqrt()
}

#[inline]
pub(super) fn closest_compatible(
    contour: &Contour,
    point: [f64; 2],
    source_normals: Option<&[[f64; 2]]>,
    normal_cosine: f64,
) -> Foot {
    contour
        .edge_index
        .closest_compatible(point, source_normals, normal_cosine)
}

#[inline]
pub(super) fn normals(contour: &Contour, point: [f64; 2]) -> SmallNormals {
    contour.edge_index.normals_at(point)
}

impl Resolver {
    pub(super) fn in_material(&self, layer: usize, point: [f64; 2]) -> bool {
        let mut inside = false;
        self.indices[layer].for_each_in_reach(point, 0.0, |index| {
            let contour = &self.layers[layer][index];
            if !contour.reliable {
                return;
            }
            if point[0] < contour.min[0]
                || point[0] > contour.max[0]
                || point[1] < contour.min[1]
                || point[1] > contour.max[1]
            {
                return;
            }
            inside ^= contour.edge_index.ray_parity(point);
        });
        inside
    }

    pub(super) fn near_boundary(&self, layer: usize, point: [f64; 2], noise: f64) -> bool {
        self.indices[layer].any_in_reach(point, noise, |index| {
            let contour = &self.layers[layer][index];
            box_distance(contour, point) <= noise
                && contour.edge_index.within_distance(point, noise)
        })
    }
}
