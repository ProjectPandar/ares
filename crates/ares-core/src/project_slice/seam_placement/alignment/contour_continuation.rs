// OrcaSlicer GCode/SeamContour.hpp and SeamContour.cpp::Resolver.
mod edge_bvh;
mod geometry;
mod index;
mod selection;

use std::collections::HashMap;

use edge_bvh::EdgeIndex;
use index::Index;

pub(super) struct Contour {
    pub(super) points: Vec<[f64; 2]>,
    pub(super) hole: bool,
    pub(super) reliable: bool,
    pub(super) width: f64,
    pub(super) nozzle: f64,
    pub(super) min: [f64; 2],
    pub(super) max: [f64; 2],
    pub(super) edge_index: EdgeIndex,
}

impl Contour {
    fn prepare(&mut self) {
        self.min = [f64::INFINITY; 2];
        self.max = [f64::NEG_INFINITY; 2];
        for point in &self.points {
            self.min[0] = self.min[0].min(point[0]);
            self.min[1] = self.min[1].min(point[1]);
            self.max[0] = self.max[0].max(point[0]);
            self.max[1] = self.max[1].max(point[1]);
        }
        if !self.points.is_empty() {
            self.edge_index = EdgeIndex::build(&self.points, self.hole);
        }
    }
}

pub(super) type Layers = Vec<Vec<Contour>>;

pub(super) struct Options {
    bounds_nozzle_factor: f64,
    radius_width_factor: f64,
    noise_width_factor: f64,
    normal_cosine: f64,
    dominance_width_factor: f64,
    dominance_angle_degrees: f64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            bounds_nozzle_factor: 1.25,
            radius_width_factor: 4.0,
            noise_width_factor: 0.125,
            normal_cosine: 0.5,
            dominance_width_factor: 0.25,
            dominance_angle_degrees: 5.0,
        }
    }
}

// Lossless variants of Outcome, Method and uncertain; only Local can be
// None/Multiple/uncertain. An empty restriction leaves the KD search unchanged.
#[derive(Clone)]
pub(super) enum Result {
    UniqueBounds(usize),
    UniqueLocal(usize),
    Multiple(Vec<usize>),
    None,
    Uncertain,
}

impl Result {
    pub(super) fn contours(&self) -> &[usize] {
        match self {
            Self::UniqueBounds(index) | Self::UniqueLocal(index) => std::slice::from_ref(index),
            Self::Multiple(indices) => indices,
            Self::None | Self::Uncertain => &[],
        }
    }
}

const UNSET_RADIUS_KEY: u64 = u64::MAX;

#[derive(Clone)]
struct PrimarySlot {
    radius_key: u64,
    result: Result,
}

type Key = (usize, usize, usize, isize, u64);

pub(super) struct Resolver {
    layers: Layers,
    indices: Vec<Index>,
    all_reliable: Vec<bool>,
    options: Options,
    vertex_base: Vec<Vec<u32>>,
    primary_cache: Vec<PrimarySlot>,
    fallback_cache: HashMap<Key, Result>,
}

impl Resolver {
    pub(super) fn new(mut layers: Layers, options: Options) -> Self {
        let build_layer = |layer: &mut Vec<Contour>| {
            let mut reliable = true;
            for contour in &mut *layer {
                contour.prepare();
                reliable &= contour.reliable;
            }
            (Index::new(layer), reliable)
        };
        #[cfg(all(
            feature = "parallel",
            any(not(target_arch = "wasm32"), feature = "wasm-threads")
        ))]
        let built: Vec<(Index, bool)> = if layers.len() > 1 {
            use rayon::prelude::*;
            layers.par_iter_mut().map(build_layer).collect()
        } else {
            layers.iter_mut().map(build_layer).collect()
        };
        #[cfg(not(all(
            feature = "parallel",
            any(not(target_arch = "wasm32"), feature = "wasm-threads")
        )))]
        let built: Vec<(Index, bool)> = layers.iter_mut().map(build_layer).collect();

        let (indices, all_reliable): (Vec<_>, Vec<_>) = built.into_iter().unzip();
        let mut vertex_base = Vec::with_capacity(layers.len());
        let mut total_vertices = 0_u32;
        for layer in &layers {
            let mut bases = Vec::with_capacity(layer.len());
            for contour in layer {
                bases.push(total_vertices);
                total_vertices += contour.points.len() as u32;
            }
            vertex_base.push(bases);
        }
        let primary_cache = vec![
            PrimarySlot {
                radius_key: UNSET_RADIUS_KEY,
                result: Result::None,
            };
            total_vertices as usize * 2
        ];

        Self {
            layers,
            indices,
            all_reliable,
            options,
            vertex_base,
            primary_cache,
            fallback_cache: HashMap::new(),
        }
    }

    pub(super) fn resolve(
        &mut self,
        (layer, contour, vertex): (usize, usize, usize),
        direction: isize,
        mut radius: f64,
    ) -> &[usize] {
        if direction != -1 && direction != 1 {
            return &[];
        }
        let source = &self.layers[layer][contour];
        if !source.reliable {
            return &[];
        }
        if radius < 0.0 {
            radius = source.width * self.options.radius_width_factor;
        }
        if !radius.is_finite() {
            return &[];
        }
        // Native's double-key comparison treats both signed zeros as equal.
        let radius_key = if radius == 0.0 { 0 } else { radius.to_bits() };
        let slot_idx =
            (self.vertex_base[layer][contour] as usize + vertex) * 2 + usize::from(direction > 0);
        if self.primary_cache[slot_idx].radius_key == radius_key {
            return self.primary_cache[slot_idx].result.contours();
        }
        if self.primary_cache[slot_idx].radius_key == UNSET_RADIUS_KEY {
            let result = self.compute_resolution((layer, contour, vertex), direction, radius);
            self.primary_cache[slot_idx] = PrimarySlot { radius_key, result };
            return self.primary_cache[slot_idx].result.contours();
        }
        let key = (layer, contour, vertex, direction, radius_key);
        if !self.fallback_cache.contains_key(&key) {
            let result = self.compute_resolution((layer, contour, vertex), direction, radius);
            self.fallback_cache.insert(key, result);
        }
        self.fallback_cache[&key].contours()
    }

    fn compute_resolution(
        &self,
        (layer, contour, vertex): (usize, usize, usize),
        direction: isize,
        radius: f64,
    ) -> Result {
        let target = layer as isize + direction;
        if target >= 0
            && (target as usize) < self.layers.len()
            && self.layers[layer][contour].points.len() >= 3
        {
            let point = self.layers[layer][contour].points[vertex];
            self.select((layer, contour), point, (direction, radius), true)
        } else {
            Result::None
        }
    }
}
