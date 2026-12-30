//! Enabled single-outline collision owner from `TreeModelVolumes.cpp/.hpp`.

mod avoidance;
mod cache;
mod collision;
mod holefree;
mod lookup;
mod placeable;
mod precalculate;
mod radius;
mod wall;

use super::super::layer_input::to_polygons;
use super::organic::TreeSettings;
use crate::TreeSupportDiagnostic;
use crate::geometry::simplification::polygons_simplify;
use crate::geometry::{
    ClipperError, Coord, CoordinateScale, ExPolygon, Polygon, union_polygons_paths,
};
pub(super) use avoidance::AvoidanceType;
use cache::RadiusLayerPolygonCache;
pub(super) use lookup::{Fallible, LoopItem, SliceLoopItem, Volumes, run_items, run_slice_items};
use radius::RadiusQuantization;

pub(super) struct TreeModelVolumes<'a> {
    settings: &'a TreeSettings,
    outlines: Vec<Vec<Polygon>>,
    pub(super) bed_area: Polygon,
    // TreeModelVolumes.cpp:148–171 keeps belt contacts separate from avoidance.
    pub(super) belt_floor: Vec<[Polygon; 1]>,
    anti_overhang: Vec<Vec<Polygon>>,
    radii: RadiusQuantization,
    max_move: Coord,
    max_move_slow: Coord,
    minimum_final_step: f32,
    avoidance_caches: [[RadiusLayerPolygonCache; 3]; 2],
    collision_cache: RadiusLayerPolygonCache,
    collision_cache_holefree: RadiusLayerPolygonCache,
    placeable_areas_cache: RadiusLayerPolygonCache,
    wall_restrictions_cache: RadiusLayerPolygonCache,
    wall_restrictions_cache_min: RadiusLayerPolygonCache,
    // TreeModelVolumes.hpp:443: false until precalculate begins.
    precalculated: bool,
    tree_support_diagnostic: Option<&'a (dyn Fn(TreeSupportDiagnostic) + Sync)>,
}

impl<'a> TreeModelVolumes<'a> {
    pub(super) fn ceil_radius(&self, radius: Coord, minimum_xy: bool) -> Coord {
        self.radii.ceil(radius, minimum_xy)
    }

    pub(super) fn next_ceil_radius(&self, radius: Coord, minimum_xy: bool) -> Coord {
        self.radii.next_ceil(radius, minimum_xy)
    }

    pub(super) fn new(
        settings: &'a TreeSettings,
        slices: &[Vec<ExPolygon>],
        mut anti_overhang: Vec<Vec<Polygon>>,
        bed_area: Polygon,
        scale: CoordinateScale,
    ) -> Result<Self, ClipperError> {
        debug_assert!(settings.xy_distance >= settings.xy_min_distance);
        // TreeModelVolumes.cpp:120-133: slice_support_blockers() returns blocker
        // layers in object-layer space; shift them by the raft count into the
        // outline index space (object layer i lives at index num_raft + i).
        if !anti_overhang.is_empty() && !settings.raft_layers.is_empty() {
            let raft = settings.raft_layers.len();
            anti_overhang.splice(0..0, (0..raft).map(|_| Vec::new()));
        }
        let mut outlines = Vec::with_capacity(settings.raft_layers.len() + slices.len());
        outlines.resize_with(settings.raft_layers.len(), Vec::new);
        for layer in slices {
            outlines.push(polygons_simplify(
                to_polygons(layer),
                settings.mesh.resolution as f64,
            )?);
        }
        Ok(Self {
            settings,
            outlines,
            bed_area,
            belt_floor: Vec::new(),
            anti_overhang,
            radii: RadiusQuantization::new(
                scale,
                settings.radius(0, 0.0),
                settings.xy_distance - settings.xy_min_distance,
            ),
            max_move: (settings.maximum_move_distance - 2).max(0),
            max_move_slow: (settings.maximum_move_distance_slow - 2).max(0),
            minimum_final_step: scale.scaled_delta(0.05) as f32,
            avoidance_caches: std::array::from_fn(|_| std::array::from_fn(|_| Default::default())),
            collision_cache: RadiusLayerPolygonCache::default(),
            collision_cache_holefree: RadiusLayerPolygonCache::default(),
            placeable_areas_cache: RadiusLayerPolygonCache::default(),
            wall_restrictions_cache: RadiusLayerPolygonCache::default(),
            wall_restrictions_cache_min: RadiusLayerPolygonCache::default(),
            precalculated: false,
            tree_support_diagnostic: None,
        })
    }

    pub(super) fn with_additional_excluded_areas(
        mut self,
        additional: Vec<Vec<Polygon>>,
    ) -> Result<Self, ClipperError> {
        // TreeModelVolumes.cpp:197-206: merge per-layer exclusion areas after
        // raft-shifting blockers into outline index space.
        if additional.is_empty() {
            return Ok(self);
        }
        if self.anti_overhang.len() < additional.len() {
            self.anti_overhang.resize_with(additional.len(), Vec::new);
        }
        for (layer, extra) in additional.into_iter().enumerate() {
            self.anti_overhang[layer].extend(extra);
            if !self.anti_overhang[layer].is_empty() {
                self.anti_overhang[layer] = union_polygons_paths(&self.anti_overhang[layer])?;
            }
        }
        Ok(self)
    }

    pub(super) fn with_tree_support_diagnostic(
        mut self,
        tree_support_diagnostic: Option<&'a (dyn Fn(TreeSupportDiagnostic) + Sync)>,
    ) -> Self {
        self.tree_support_diagnostic = tree_support_diagnostic;
        self
    }

    pub(super) fn report(&self, event: TreeSupportDiagnostic) {
        if let Some(report) = self.tree_support_diagnostic {
            report(event);
        }
    }

    pub(super) fn collision(
        &mut self,
        radius: Coord,
        layer: usize,
        minimum_xy: bool,
    ) -> Result<&[Polygon], ClipperError> {
        let radius = self.radii.ceil(radius, minimum_xy);
        if self.collision_cache.area(radius, layer).is_none() {
            if self.precalculated {
                self.report(TreeSupportDiagnostic::NotPrecalculatedCollision);
            }
            self.calculate_collision(radius, layer)?;
        }
        Ok(self
            .collision_cache
            .area(radius, layer)
            .expect("calculated collision inserted every requested layer"))
    }

    fn cached_collision(
        &self,
        radius: Coord,
        layer: usize,
        minimum_xy: bool,
    ) -> Option<&[Polygon]> {
        self.collision_cache
            .area(self.radii.ceil(radius, minimum_xy), layer)
    }

    pub(super) fn collision_lower_bound_area(
        &self,
        layer: usize,
        max_radius: Coord,
    ) -> Option<(Coord, &[Polygon])> {
        self.collision_cache.lower_bound_area(max_radius, layer)
    }

    pub(super) fn clear_all_but_object_collision(&mut self) {
        // The source intentionally retains the complete collision cache.
        self.collision_cache_holefree = RadiusLayerPolygonCache::default();
        self.avoidance_caches =
            std::array::from_fn(|_| std::array::from_fn(|_| Default::default()));
        self.placeable_areas_cache.clear_all_but_radius_zero();
        self.wall_restrictions_cache = RadiusLayerPolygonCache::default();
        self.wall_restrictions_cache_min = RadiusLayerPolygonCache::default();
    }
}
