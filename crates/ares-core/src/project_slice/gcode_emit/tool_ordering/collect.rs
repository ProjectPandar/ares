//! `ToolOrdering::collect_extruders` region roles and support selectors.

use super::LayerTools;
use crate::options::flush_matrix::FlushTable;
use crate::project_slice::{
    island_print_order::OrderedExtrusionLayer,
    perimeters::classic::traversal::PreparedPostClassicTraversal,
};
use crate::{ExtrusionRole, ObjectOptions};

pub(super) struct CollectedLayers {
    pub(super) layers: Vec<LayerTools>,
    pub(super) object_bottom_z: f64,
    pub(super) max_object_layer_height: f64,
    pub(super) used_mixed_filaments: Vec<usize>,
}

pub(in crate::project_slice::gcode_emit) fn object_options(
    traversal: &PreparedPostClassicTraversal,
    object: usize,
) -> &ObjectOptions {
    let source = traversal.objects[object]
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .object
        .identity()
        .0;
    &traversal
        .resolved
        .objects
        .iter()
        .find(|object| object.source_object_index == source)
        .expect("print object retains resolved source")
        .object
}

pub(super) fn object(
    target: &mut LayerTools,
    layer: &OrderedExtrusionLayer,
    traversal: &PreparedPostClassicTraversal,
    object: usize,
    extruder_override: Option<usize>,
) {
    let regions = traversal.objects[object]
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
    let options = object_options(traversal, object);
    // `ToolOrdering.cpp:509,846-890`: both `ByLayer` and `ByObject`
    // constructors set `m_print_config_ptr`, so an extruder joins
    // `LayerTools` only when its region has a non-overriddable entity —
    // `is_overriddable_and_mark` admits every role under
    // `flush_into_objects` and internal infill under `flush_into_infill`
    // (`ToolOrdering.cpp:1586-1596`).
    let runtime = &traversal.resolved.views.runtime_gcode;
    let soluble = |id: usize| {
        runtime
            .filament_soluble
            .0
            .get(id)
            .is_some_and(|value| value.0)
    };
    let selected_tool = |id: i32| {
        extruder_override.map_or_else(|| (id.max(1) - 1) as usize, |extruder| extruder - 1)
    };
    for (usage, region) in layer.tool_regions.iter().zip(regions) {
        let region_options = &region.options;
        let has_inner_wall = region_options.wall_loops.0 > 1 && usage.inner_wall;
        // Walls are overriddable only under flush_into_objects (they are
        // never `erInternalInfill`); a soluble filament of a whole wall
        // collection keeps its extruder (`is_overriddable`'s first check).
        let walls_nonoverriddable = !options.flush_into_objects.0
            || (usage.outer_wall_collection
                && soluble(selected_tool(region_options.outer_wall_filament_id.0)))
            || (usage.inner_wall_collection
                && soluble(selected_tool(region_options.inner_wall_filament_id.0)));
        if usage.perimeters && walls_nonoverriddable {
            target.extruders.push(
                extruder_override.unwrap_or(region_options.outer_wall_filament_id.0 as usize),
            );
            if extruder_override.is_none() && has_inner_wall {
                target
                    .extruders
                    .push(region_options.inner_wall_filament_id.0 as usize);
            }
        }
        let categories = [
            (
                usage.internal_solid,
                options.flush_into_objects.0,
                region_options.internal_solid_filament_id.0,
            ),
            (
                usage.top,
                options.flush_into_objects.0,
                region_options.top_surface_filament_id.0,
            ),
            (
                usage.bottom,
                options.flush_into_objects.0,
                region_options.bottom_surface_filament_id.0,
            ),
            (
                usage.infill,
                options.flush_into_objects.0 || options.flush_into_infill.0,
                region_options.sparse_infill_filament_id.0,
            ),
            // `ToolOrdering.cpp:160–165,3394–3405`: standalone GapFill
            // lies inside the outer wall; with one wall the inner filament
            // is not in use (v2.5.5 8288976d).
            (
                usage.outer_wall_fill,
                options.flush_into_objects.0,
                if usage.gap_fill_only && region_options.wall_loops.0 > 1 {
                    region_options.inner_wall_filament_id.0
                } else {
                    region_options.outer_wall_filament_id.0
                },
            ),
        ];
        // Upstream pushes the whole category block when ANY present fill
        // is non-overriddable (`something_nonoverriddable`, :718-733);
        // soluble filaments are never overriddable.
        let fills_nonoverriddable = categories.iter().any(|&(present, overridable, id)| {
            present && (!overridable || soluble(selected_tool(id)))
        });
        let has_fill = categories.iter().any(|&(present, _, _)| present);
        match extruder_override {
            Some(extruder) if has_fill && fills_nonoverriddable => {
                target.extruders.push(extruder);
            }
            None if fills_nonoverriddable => target.extruders.extend(
                categories
                    .into_iter()
                    .filter(|&(present, _, _)| present)
                    .map(|(_, _, id)| id as usize),
            ),
            _ => {}
        }
        target.has_object |= usage.perimeters
            || usage.outer_wall_fill
            || usage.internal_solid
            || usage.top
            || usage.bottom
            || usage.infill;
    }
}

pub(super) fn support(
    target: &mut LayerTools,
    roles: impl Iterator<Item = ExtrusionRole>,
    options: &ObjectOptions,
    traversal: &PreparedPostClassicTraversal,
    candidates: &[usize],
) {
    let mut base = false;
    let mut interface = false;
    for role in roles {
        base |= matches!(
            role,
            ExtrusionRole::SupportMaterial | ExtrusionRole::SupportTransition
        );
        interface |= role == ExtrusionRole::SupportMaterialInterface;
    }
    target.has_support |= base || interface;
    let base_id = options.support_filament.0 as usize;
    let interface_id = options.support_interface_filament.0 as usize;
    if base {
        if base_id > 0 || !interface || interface_id == 0 || target.has_object {
            target.extruders.push(base_id);
        } else {
            let current = options
                .support_interface_not_for_body
                .0
                .then_some(interface_id - 1);
            let next = next_support_extruder(traversal, interface_id, current, candidates);
            target.extruders.push(next.map_or(0, |id| id + 1));
        }
    }
    if interface {
        target.extruders.push(interface_id);
    }
}

fn next_support_extruder(
    traversal: &PreparedPostClassicTraversal,
    interface_id: usize,
    current: Option<usize>,
    candidates: &[usize],
) -> Option<usize> {
    let runtime = &traversal.resolved.views.runtime_gcode;
    let print = &traversal.resolved.views.full.project.print;
    let values = &print.flush_volumes_matrix.0;
    let nozzles = print.nozzle_diameter.0.len().max(1);
    let block_len = values.len() / nozzles;
    let width = ((block_len as f64).sqrt() + 1e-4) as usize;
    let matrix = FlushTable::head(values, nozzles, 0, width);
    let mut next = current;
    let mut minimum = f32::MAX;
    for &id in candidates {
        // ToolOrdering.cpp:978-983 reads past the matrix for a raw id above the filament
        // count (undefined); a filament that does not exist has no flush entry.
        if id >= width {
            continue;
        }
        let soluble = crate::options::vector_at::bool_def(
            &runtime.filament_soluble.0,
            id,
            "filament_soluble",
        );
        if soluble || Some(id) == current {
            continue;
        }
        let cost = matrix.cell_f32(interface_id - 1, id);
        if cost < minimum {
            next = Some(id);
            minimum = cost;
        }
    }
    next
}

/// `Print::extruders(false)` candidate set, without custom G-code tools.
pub(in crate::project_slice::gcode_emit) fn print_extruders(
    traversal: &PreparedPostClassicTraversal,
) -> Vec<usize> {
    crate::project_slice::extruders::print_extruders(
        traversal.project.objects(),
        &traversal.resolved.objects,
        &traversal.resolved.views.full,
        traversal.resolved.logical_filament_count,
    )
}
