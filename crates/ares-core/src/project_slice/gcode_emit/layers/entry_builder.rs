//! Per-entry `EntryGeometry` builder — the traversal-lookup closure from
//! `layers::append`, hoisted into a struct so the borrow set can be passed
//! to the group emit helpers as one `&mut` argument.

use std::sync::Arc;

use super::{entry::EntryGeometry, schedule::LayerToPrint};
use crate::geometry::ExPolygon;
use crate::project_slice::extrusion_islands::PreparedPostExtrusionIslands;
use crate::project_slice::gcode_emit::motion::{CurledLine, LowerBoundaryIndex};
use crate::project_slice::island_print_order::{self, NearestSeamLayer, OrderedExtrusionLayer};
use crate::project_slice::perimeters::classic::traversal::types::PreparedPostClassicTraversal;

#[derive(Clone, Default)]
struct EstimatorHistory {
    previous: Option<usize>,
}

pub(super) struct EntryBuilder<'a> {
    traversal: &'a PreparedPostClassicTraversal,
    top_surfaces: &'a [Vec<Vec<ExPolygon>>],
    nearest_seam_plans: &'a [Vec<NearestSeamLayer>],
    curled_lines: &'a [Vec<Vec<CurledLine>>],
    island_predecessor: &'a PreparedPostExtrusionIslands,
    estimator_history: Vec<EstimatorHistory>,
    lower_boundaries: Vec<Vec<Arc<LowerBoundaryIndex>>>,
    empty_boundary: Arc<LowerBoundaryIndex>,
    layer_boundary_cache: std::collections::HashMap<(usize, usize), std::rc::Rc<[ExPolygon]>>,
    /// The chunk's EXTERNAL-boundary slices, instance-translated
    /// (`get_boundary_external`, `AvoidCrossingPerimeters.cpp:1172-1177`),
    /// installed once per chunk by `layers/drive.rs`.
    pub(super) boundary_slices: std::rc::Rc<[ExPolygon]>,
}

impl<'a> EntryBuilder<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        traversal: &'a PreparedPostClassicTraversal,
        top_surfaces: &'a [Vec<Vec<ExPolygon>>],
        curled_lines: &'a [Vec<Vec<CurledLine>>],
        nearest_seam_plans: &'a [Vec<NearestSeamLayer>],
        island_predecessor: &'a PreparedPostExtrusionIslands,
        cancel: &crate::CancelToken,
    ) -> Self {
        let empty_boundary = Arc::new(LowerBoundaryIndex::empty());
        let lower_boundaries = build_lower_boundaries(traversal, &empty_boundary, cancel);
        Self {
            traversal,
            top_surfaces,
            curled_lines,
            nearest_seam_plans,
            island_predecessor,
            estimator_history: vec![EstimatorHistory::default(); traversal.objects.len()],
            lower_boundaries,
            empty_boundary,
            layer_boundary_cache: std::collections::HashMap::new(),
            boundary_slices: std::rc::Rc::from([]),
        }
    }

    /// GCode.cpp:5102–5108,6995–7001: only a printed object layer with
    /// an enabled overhang estimator advances the history. Support-only
    /// chunks and empty geometric slices must not become its reference.
    pub(super) fn prepare_overhang(
        &mut self,
        entries: &[LayerToPrint],
        objects: &[Vec<OrderedExtrusionLayer>],
    ) {
        let overhang_fan = self
            .traversal
            .resolved
            .views
            .full
            .filament
            .print
            .enable_overhang_bridge_fan
            .0
            .iter()
            .any(|enabled| enabled.0);
        for entry in entries {
            let Some(layer_index) = entry.object_layer else {
                continue;
            };
            let object_index = entry.object_index;
            let regions = self.traversal.objects[object_index]
                .predecessor
                .predecessor
                .predecessor
                .predecessor
                .object
                .as_parts()
                .0
                .as_parts()
                .0
                .as_parts()
                .2;
            let prepares = objects[object_index][layer_index]
                .tool_regions
                .iter()
                .zip(regions)
                .any(|(usage, region)| {
                    (usage.perimeters
                        || usage.outer_wall_fill
                        || usage.internal_solid
                        || usage.top
                        || usage.bottom
                        || usage.infill)
                        && (overhang_fan || region.options.enable_overhang_speed.any_enabled())
                });
            if prepares {
                // `ExtrusionProcessor.hpp:528-536 (v2.5.5)`: measure against
                // the layer below, not the last layer that happened to be
                // prepared (process_layer skips overhang-disabled layers).
                self.estimator_history[object_index].previous = layer_index.checked_sub(1);
            }
        }
    }

    pub(super) fn origin_boundary(
        &self,
        traversal: &crate::project_slice::perimeters::classic::traversal::PreparedPostClassicTraversal,
        entries: &[super::schedule::LayerToPrint],
        chunk_spacing: f32,
    ) -> super::super::motion::OriginBoundary {
        super::group::origin_boundary(traversal, entries, &self.boundary_slices, chunk_spacing)
    }

    pub(super) fn geometry(
        &mut self,
        object_index: usize,
        layer_index: usize,
        chunk_perimeter_spacing: f32,
    ) -> EntryGeometry<'a> {
        let previous = self.estimator_history[object_index].previous;
        let lower_boundary = Some(
            previous
                .and_then(|layer| self.lower_boundaries[object_index].get(layer))
                .cloned()
                .unwrap_or_else(|| Arc::clone(&self.empty_boundary)),
        );
        EntryGeometry {
            top_surfaces: self.top_surfaces[object_index]
                .get(layer_index)
                .map(|expolygons| expolygons.iter().collect::<Vec<_>>())
                .unwrap_or_default(),
            lower_boundary,
            nearest_penalties: self
                .nearest_seam_plans
                .get(object_index)
                .and_then(|plans| plans.get(layer_index)),
            previous_curled: self
                .curled_lines
                .get(object_index)
                .and_then(|layers| previous.and_then(|index| layers.get(index)))
                .map_or(&[], |lines| lines),
            layer_slices: super::super::layer_boundary_slices_rc(
                self.traversal,
                object_index,
                layer_index,
                &mut self.layer_boundary_cache,
            ),
            internal_surfaces: island_print_order::internal_surfaces(
                self.island_predecessor,
                object_index,
                layer_index,
            ),
            chunk_slices: std::rc::Rc::clone(&self.boundary_slices),
            chunk_perimeter_spacing,
        }
    }
}

fn build_lower_boundaries(
    traversal: &PreparedPostClassicTraversal,
    empty_boundary: &Arc<LowerBoundaryIndex>,
    cancel: &crate::CancelToken,
) -> Vec<Vec<Arc<LowerBoundaryIndex>>> {
    let overhang_fan = traversal
        .resolved
        .views
        .full
        .filament
        .print
        .enable_overhang_bridge_fan
        .0
        .iter()
        .any(|enabled| enabled.0);
    let scale_factor = traversal.scale.factor();
    let mut tasks = Vec::new();
    let mut out: Vec<Vec<Arc<LowerBoundaryIndex>>> = traversal
        .objects
        .iter()
        .map(|obj| vec![Arc::clone(empty_boundary); obj.physical_layers().len()])
        .collect();
    for (obj_idx, obj) in traversal.objects.iter().enumerate() {
        let regions = obj
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .object
            .as_parts()
            .0
            .as_parts()
            .0
            .as_parts()
            .2;
        let needs_overhang = overhang_fan
            || regions.iter().any(|r| {
                let len = r.options.enable_overhang_speed.0.len().max(1);
                (0..len).any(|nozzle| r.options.enable_overhang_speed.get_at(nozzle))
            });
        if !needs_overhang {
            continue;
        }
        for layer_idx in 0..obj.physical_layers().len() {
            if let Some(slices) = obj.slices(layer_idx)
                && !slices.is_empty()
            {
                tasks.push((obj_idx, layer_idx, slices));
            }
        }
    }
    let built = crate::parallel::par_range_map_try(tasks.len(), cancel, |idx| {
        let (_, _, slices) = tasks[idx];
        Ok(Arc::new(LowerBoundaryIndex::from_slices(
            slices,
            scale_factor,
        )))
    })
    .expect("uncanceled LowerBoundaryIndex build cannot fail");
    for ((obj_idx, layer_idx, _), tree) in tasks.into_iter().zip(built) {
        out[obj_idx][layer_idx] = tree;
    }
    out
}
