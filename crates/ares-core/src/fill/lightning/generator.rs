//! `FillLightning::Generator` (`src/libslic3r/Fill/Lightning/Generator.cpp`):
//! builds the lightning tree across ALL layers top-to-bottom, then
//! `getTreesForLayer(layer_id)` returns the per-layer `Layer` whose
//! `convertToLines` emits the infill. `generateInitialInternalOverhangs`
//! computes the per-layer overhang (internal surfaces minus walls via
//! `m_wall_supporting_radius`); `generateTrees` propagates trees downward.

use crate::geometry::{
    BoundingBox, ClipperError, Coord, CoordinateScale, EdgeGrid, ExPolygon, JoinType, Point,
    Polygon, Polyline, difference_polygons_ex, offset_paths,
};

use super::layer::Layer;
use super::layer_geom::GroundingContext;
use super::tree_geom::FrozenLayer;
use super::tree_node::{Node, PropagationSettings};

/// `to_polygons(ExPolygons)` — flatten each expolygon to contour+holes.
fn to_polygons(expolys: &[ExPolygon]) -> Vec<Polygon> {
    let mut out = Vec::with_capacity(expolys.iter().map(|e| 1 + e.holes().len()).sum());
    for e in expolys {
        out.push(e.contour().clone());
        out.extend(e.holes().iter().cloned());
    }
    out
}

/// `FillLightning::Generator` (`Send + Sync` frozen per-layer trees).
pub(crate) struct Generator {
    frozen_layers: Vec<FrozenLayer>,
}

struct TreeBuilder {
    supporting_radius: Coord,
    wall_supporting_radius: Coord,
    prune_length: Coord,
    straightening_max_distance: Coord,
    overhang_per_layer: Vec<Vec<Polygon>>,
    lightning_layers: Vec<Layer>,
    locator_cell_size: Coord,
}

/// Infill constructor inputs from `Generator.cpp:66-99`.
pub(crate) struct InfillSettings {
    pub(crate) layer_height: f64,
    pub(crate) infill_line_width: f64,
    pub(crate) line_width: f64,
    pub(crate) nozzle_diameter: f64,
    pub(crate) multiline: i32,
    pub(crate) density_percent: f64,
    pub(crate) overhang_angle_deg: f64,
    pub(crate) prune_angle_deg: f64,
    pub(crate) straightening_angle_deg: f64,
    pub(crate) scale: CoordinateScale,
}

pub(crate) struct SupportSettings {
    pub(crate) layer_height: f64,
    pub(crate) infill_line_width: f64,
    pub(crate) line_width: f64,
    pub(crate) max_nozzle_diameter: f64,
    pub(crate) scale: CoordinateScale,
}

impl Generator {
    /// Support constructor and `generateTreesforSupport` (`Generator.cpp:104-145,236-285`).
    pub(crate) fn for_support(
        contours: &[Vec<Polygon>],
        overhangs: Vec<Vec<Polygon>>,
        density: f32,
        settings: &SupportSettings,
    ) -> Result<Self, ClipperError> {
        let scale = settings.scale;
        let mut width = scale.scaled_delta(settings.infill_line_width) as f32;
        if f64::from(width) < 0.0001 {
            let fallback = if settings.line_width < 0.0001 {
                f64::from(1.125_f32 * settings.max_nozzle_diameter as f32)
            } else {
                settings.line_width
            };
            width = scale.scaled_delta(fallback) as f32;
        }
        let density = 0.15_f32.max(density);
        let supporting_radius = (width as Coord as f32 / density) as Coord;
        let growth_radius = (scale.scaled_delta(settings.layer_height)
            * std::f64::consts::FRAC_PI_4.tan()) as Coord;
        let locator_cell_size = super::layer::locator_cell_size(scale);
        let mut builder = TreeBuilder {
            supporting_radius,
            wall_supporting_radius: growth_radius,
            prune_length: growth_radius,
            straightening_max_distance: growth_radius,
            overhang_per_layer: overhangs,
            lightning_layers: (0..contours.len())
                .map(|_| Layer::new(locator_cell_size))
                .collect(),
            locator_cell_size,
        };
        builder.generate_trees(contours)?;
        Ok(builder.freeze())
    }

    /// `Generator::Generator` params (Generator.cpp:66-99): supporting radius
    /// `width*100*multiline/density`, and the overhang/prune/straighten radii
    /// from `layer_height * tan(angle)`.
    pub(crate) fn new(
        layer_internal_outlines: Vec<Vec<Polygon>>,
        InfillSettings {
            layer_height,
            infill_line_width,
            line_width,
            nozzle_diameter,
            multiline,
            density_percent,
            overhang_angle_deg,
            prune_angle_deg,
            straightening_angle_deg,
            scale,
        }: InfillSettings,
    ) -> Result<Self, ClipperError> {
        // `m_infill_extrusion_width = scaled<float>(sparse.get_abs_value(nozzle))`
        // (Generator.cpp:79) — scale-domain FLOAT. `float(mm*1e6)` rounds
        // 0.42*1e6=419999.9999 up to 420000.0; a coord_t truncation would give
        // 419999. EPSILON fallback (Generator.cpp:83-88) to `line_width` or
        // `Flow::auto_extrusion_width` = 1.125*nozzle when the sparse width ~0.
        let scaled_float = |mm: f64| (mm / scale.factor()) as f32;
        // `EPSILON` is the libslic3r.h:52 DOUBLE epsilon `1e-4` — the
        // comparison promotes the f32 width to f64 (a scaled `1e-4_f32` is
        // ~0.00009999999747 < 0.0001, so upstream takes the fallback).
        const EPSILON: f64 = 1e-4;
        let mut infill_extrusion_width = scaled_float(infill_line_width);
        if f64::from(infill_extrusion_width) < EPSILON {
            // `Flow::auto_extrusion_width` multiplies in FLOAT (Flow.cpp:21-34):
            // `1.125f * nozzle_f` — keep the f32 product, not a double one.
            let fallback_mm = if line_width < EPSILON {
                f64::from(1.125_f32 * nozzle_diameter as f32)
            } else {
                line_width
            };
            infill_extrusion_width = scaled_float(fallback_mm);
        }
        let layer_thickness = scale.scaled_delta(layer_height);
        let locator_cell_size = super::layer::locator_cell_size(scale);
        // `m_supporting_radius = coord_t(m_infill_extrusion_width) * 100 * n_multiline /
        // sparse_infill_density` (Generator.cpp:90): `coord_t(float)` truncates the
        // scale-domain width FIRST (420000.5 → 420000), then the integer product
        // promotes to double for the division and truncates back — NOT f64-f64.
        let supporting_radius =
            (infill_extrusion_width as Coord as f64 * 100.0 * f64::from(multiline)
                / density_percent.max(f64::EPSILON)) as Coord;
        let wall_supporting_radius =
            (layer_thickness * overhang_angle_deg.to_radians().tan()) as Coord;
        let prune_length = (layer_thickness * prune_angle_deg.to_radians().tan()) as Coord;
        let straightening_max_distance =
            (layer_thickness * straightening_angle_deg.to_radians().tan()) as Coord;

        let n = layer_internal_outlines.len();
        let overhang_per_layer =
            generate_initial_internal_overhangs(&layer_internal_outlines, wall_supporting_radius)?;
        let mut builder = TreeBuilder {
            supporting_radius,
            wall_supporting_radius,
            prune_length,
            straightening_max_distance,
            overhang_per_layer,
            lightning_layers: (0..n).map(|_| Layer::new(locator_cell_size)).collect(),
            locator_cell_size,
        };
        builder.generate_trees(&layer_internal_outlines)?;
        Ok(builder.freeze())
    }

    /// `getTreesForLayer` + `convertToLines`.
    pub(crate) fn convert_to_lines(
        &self,
        layer_id: usize,
        limit_to_outline: &[Polygon],
        line_overlap: Coord,
    ) -> Result<Vec<Polyline>, ClipperError> {
        self.frozen_layers[layer_id].convert_to_lines(limit_to_outline, line_overlap)
    }
}

/// `generateInitialInternalOverhangs` (Generator.cpp:151):
/// `diff(offset(infill_here, -wall_radius), infill_above)` per layer.
fn generate_initial_internal_overhangs(
    layer_outlines: &[Vec<Polygon>],
    wall_supporting_radius: Coord,
) -> Result<Vec<Vec<Polygon>>, ClipperError> {
    let compute = |layer_nr: usize| -> Result<Vec<Polygon>, ClipperError> {
        let infill_area_here = &layer_outlines[layer_nr];
        if infill_area_here.is_empty() {
            return Ok(Vec::new());
        }
        let shrunk = offset_paths(
            infill_area_here,
            -wall_supporting_radius as f32,
            JoinType::Miter,
            3.0,
        )?;
        if shrunk.is_empty() {
            return Ok(Vec::new());
        }
        let infill_area_above = layer_outlines
            .get(layer_nr + 1)
            .map_or(&[][..], Vec::as_slice);
        Ok(to_polygons(&difference_polygons_ex(
            &shrunk,
            infill_area_above,
        )?))
    };
    #[cfg(all(
        feature = "parallel",
        any(not(target_arch = "wasm32"), feature = "wasm-threads")
    ))]
    if layer_outlines.len() > 1 {
        use rayon::prelude::*;
        let results: Vec<Result<Vec<Polygon>, ClipperError>> = (0..layer_outlines.len())
            .into_par_iter()
            .map(compute)
            .collect();
        return results.into_iter().collect();
    }
    (0..layer_outlines.len()).map(compute).collect()
}

impl TreeBuilder {
    fn freeze(self) -> Generator {
        let frozen_layers = self
            .lightning_layers
            .into_iter()
            .map(|layer| FrozenLayer::from_roots(&layer.tree_roots))
            .collect();
        Generator { frozen_layers }
    }

    /// `generateTrees` (Generator.cpp:179) — top-to-bottom grow/reconnect/propagate.
    fn generate_trees(&mut self, layer_outlines: &[Vec<Polygon>]) -> Result<(), ClipperError> {
        let n = layer_outlines.len();
        if n == 0 {
            return Ok(());
        }
        let eps = 100; // SCALED_EPSILON at the 1e6 scale
        let top = n - 1;
        let top_bbox = BoundingBox::from_polygons(&layer_outlines[top]).map(|b| b.inflated(eps));
        let mut locator_defined = top_bbox.is_some();
        let top_init = top_bbox
            .unwrap_or_else(|| BoundingBox::new(Point::new(0, 0), Point::new(0, 0)).inflated(eps));
        let mut outlines_locator = EdgeGrid::new_from_contours(
            layer_outlines[top].iter().map(|p| p.points()),
            top_init.min(),
            top_init.max(),
            self.locator_cell_size,
        )?;

        for layer_id in (0..=top).rev() {
            let current_outlines = &layer_outlines[layer_id];
            let current_bbox = BoundingBox::from_polygons(current_outlines)
                .unwrap_or(BoundingBox::new(Point::new(0, 0), Point::new(0, 0)));
            // `to_be_reconnected_tree_roots = tree_roots` — a shared_ptr vector
            // COPY (`Generator.cpp:210`), NOT a move: the roots stay in
            // `tree_roots` so `std::find` inside `reconnectRoots` locates them.
            let to_be_reconnected = self.lightning_layers[layer_id].tree_roots.clone();
            let overhang = std::mem::take(&mut self.overhang_per_layer[layer_id]);
            let context = GroundingContext {
                outlines: current_outlines,
                bbox: current_bbox,
                locator: &outlines_locator,
                supporting_radius: self.supporting_radius,
                wall_supporting_radius: self.wall_supporting_radius,
            };
            self.lightning_layers[layer_id].generate_new_trees(&overhang, &context)?;
            self.lightning_layers[layer_id].reconnect_roots(to_be_reconnected, &context);

            if layer_id == 0 {
                return Ok(());
            }
            let below_outlines = &layer_outlines[layer_id - 1];
            let below_bbox = merge_locator_and_tree_bbox(
                locator_defined.then_some(&outlines_locator),
                &self.lightning_layers[layer_id],
                BoundingBox::from_polygons(below_outlines).map(|b| b.inflated(eps)),
                eps,
            );
            locator_defined = below_bbox.is_some();
            let below_init = below_bbox.unwrap_or_else(|| {
                BoundingBox::new(Point::new(0, 0), Point::new(0, 0)).inflated(eps)
            });
            outlines_locator = EdgeGrid::new_from_contours(
                below_outlines.iter().map(|p| p.points()),
                below_init.min(),
                below_init.max(),
                self.locator_cell_size,
            )?;

            let trees = self.lightning_layers[layer_id].tree_roots.clone();
            let mut lower_trees = Vec::new();
            let settings = PropagationSettings {
                prune_distance: self.prune_length,
                smooth_magnitude: self.straightening_max_distance,
                max_remove_colinear_dist: self.locator_cell_size / 2,
            };
            for tree in &trees {
                Node::propagate_to_next_layer(
                    tree,
                    &mut lower_trees,
                    below_outlines,
                    &outlines_locator,
                    &settings,
                );
            }
            self.lightning_layers[layer_id - 1].tree_roots = lower_trees;
        }
        Ok(())
    }
}

fn merge_bbox(current: Option<BoundingBox>, other: BoundingBox) -> Option<BoundingBox> {
    Some(match current {
        Some(mut bbox) => {
            bbox.merge_point(other.min());
            bbox.merge_point(other.max());
            bbox
        }
        None => other,
    })
}

fn extend_node_extents(node: &super::tree_node::NodeSPtr, bbox: &mut Option<BoundingBox>) {
    let borrowed = node.borrow();
    let p = borrowed.p;
    *bbox = merge_bbox(*bbox, BoundingBox::new(p, p));
    for child in &borrowed.children {
        extend_node_extents(child, bbox);
    }
}

/// `below_outlines_bbox.merge(locator.bbox) ; .merge(tree_roots extents)`
/// (`Generator.cpp:244-252, 293-301`, `TreeNode.hpp:296-310`).
fn merge_locator_and_tree_bbox(
    locator: Option<&EdgeGrid>,
    layer: &Layer,
    mut bbox: Option<BoundingBox>,
    eps: Coord,
) -> Option<BoundingBox> {
    if let Some(locator) = locator {
        let (lmin, lmax) = locator.bounds();
        bbox = merge_bbox(bbox, BoundingBox::new(lmin, lmax));
    }
    if !layer.tree_roots.is_empty() {
        let mut tree_bbox = None;
        for root in &layer.tree_roots {
            extend_node_extents(root, &mut tree_bbox);
        }
        if let Some(tb) = tree_bbox {
            bbox = merge_bbox(bbox, tb.inflated(eps));
        }
    }
    bbox
}
