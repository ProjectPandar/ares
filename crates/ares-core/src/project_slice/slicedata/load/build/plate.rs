//! Builds the whole-plate loaded emit predecessor chain.

use crate::SliceError;
use crate::project_slice::{
    compensation::{PostCompensationPrintObject, PreparedPostCompensation},
    extrusion_islands, fill_entities, island_print_order,
    layers::PlannedLayer,
    perimeters::{
        self,
        classic::{
            PostClassicPreludePrintObject,
            hierarchy::PostClassicHierarchyPrintObject,
            onion::PostClassicOnionPrintObject,
            top_split::PostClassicTopSplitPrintObject,
            traversal::{PostClassicTraversalPrintObject, PreparedPostClassicTraversal},
        },
    },
    prepare_infill::{
        bridge_over_infill::transaction::PreparedPostBridgeOverInfill,
        combine_infill::PreparedPostInfillCombination,
        external_surfaces::PreparedPostExternalSurfaces,
        horizontal_shell_propagation::PreparedPostHorizontalShellPropagation,
        surface_type_detection::PreparedSurfaceTypeObject,
    },
    region_slices::PostRegionPrintObject,
    shared, top_surfaces,
};

use super::super::LoadedPlateState;
use super::helpers::{prelude_record, traversal_record};
use super::{
    build_fill_layers, build_first_layer_groups, build_regions, build_support_layers,
    build_surface_records,
};

pub(in crate::project_slice) fn build(
    state: LoadedPlateState,
    context: &mut crate::SlicerContext,
) -> Result<island_print_order::PreparedPostIslandPrintOrder, SliceError> {
    let LoadedPlateState {
        project,
        resolved,
        config_block,
        scale,
        validation_warnings,
        mut planned_objects,
        object,
    } = state;
    let resolved_object = resolved.objects.first().ok_or_else(|| {
        SliceError::InvalidInput("loaded plate has no resolved object".to_owned())
    })?;
    let source = &project.objects()[resolved_object.source_object_index];
    let mut plan = planned_objects
        .pop()
        .ok_or_else(|| SliceError::InvalidInput("loaded plate has no planned object".to_owned()))?;
    plan.layers = object
        .layers
        .iter()
        .map(|layer| PlannedLayer {
            id: layer.layer_id,
            height: layer.height,
            print_z: layer.print_z,
            slice_z: layer.slice_z,
        })
        .collect();
    let layer_count = object.layers.len();
    let region_count = resolved_object.all_regions.len();
    let gradient_volume_ids = crate::project::region_graph::object_region_graph(
        source,
        resolved_object,
        &resolved.views.full.filament.region,
        resolved.logical_filament_count,
        &resolved.process_variant_indices,
    )
    .all_regions
    .into_iter()
    .map(|region| region.gradient_volume_id)
    .collect::<Vec<_>>();
    if gradient_volume_ids.len() != region_count {
        return Err(SliceError::UnsupportedProjectFeature(
            "slicedata region reconstruction does not match the resolved region graph \
             (Print.cpp:7015-7032)"
                .to_owned(),
        ));
    }
    let first_layer_groups = build_first_layer_groups(&object, source)?;
    let (regions, raw_slices) = build_regions(
        &object,
        resolved_object,
        layer_count,
        region_count,
        &gradient_volume_ids,
    )?;
    let lslices = object
        .layers
        .iter()
        .map(|layer| layer.sliced_polygons.clone())
        .collect::<Vec<_>>();
    let post_regions = PostRegionPrintObject {
        plan: plan.clone(),
        volume_slices: Vec::new(),
        regions,
    };
    let compensated = PostCompensationPrintObject::from_loaded(
        post_regions,
        first_layer_groups,
        lslices,
        raw_slices,
    );
    let compensated = PreparedPostCompensation {
        project,
        resolved: Box::new(resolved),
        config_block,
        scale,
        objects: vec![compensated],
        validation_warnings,
        reuse_shared: context.reuses_shared_clone_geometry(),
        loaded: None,
    };
    let cancel = context.cancel_token();
    let inputs = perimeters::finish_post_perimeter_inputs(compensated, &cancel)?;
    let input = inputs.objects.into_iter().next().ok_or_else(|| {
        SliceError::InvalidInput("loaded plate has no perimeter input".to_owned())
    })?;
    let project = inputs.project;
    let resolved = inputs.resolved;
    let config_block = inputs.config_block;
    let scale = inputs.scale;
    let resolved_object = resolved.objects.first().ok_or_else(|| {
        SliceError::InvalidInput("loaded plate has no resolved object".to_owned())
    })?;
    let slots = input.records.len();
    let raft_layers = resolved_object.object.raft_layers.0;
    let mut prelude_records = Vec::with_capacity(slots);
    let mut traversal_records = Vec::with_capacity(slots);
    for record in &input.records {
        let Some(record) = record else {
            prelude_records.push(None);
            traversal_records.push(None);
            continue;
        };
        prelude_records.push(Some(prelude_record(record, scale)?));
        traversal_records.push(Some(traversal_record(
            record,
            resolved_object,
            &object,
            scale,
            raft_layers,
        )?));
    }
    let surface_records = build_surface_records(&object, &input, layer_count, region_count)?;
    let fill_layers = build_fill_layers(&object, layer_count);
    let prelude = PostClassicPreludePrintObject {
        object: input,
        records: prelude_records,
    };
    let top_split = PostClassicTopSplitPrintObject {
        predecessor: prelude,
        records: vec![None; slots],
    };
    let onion = PostClassicOnionPrintObject {
        predecessor: top_split,
        records: vec![None; slots],
    };
    let hierarchy = PostClassicHierarchyPrintObject {
        predecessor: onion,
        records: vec![None; slots],
    };
    let traversal = PreparedPostClassicTraversal {
        project,
        resolved: Box::new(resolved),
        config_block,
        scale,
        adaptive_octrees: crate::fill::adaptive::AdaptiveOctreeCache::new(),
        placeholder_cache:
            crate::project_slice::gcode_emit::placeholders::PlaceholderCache::default(),
        calibration: context.calibration.clone(),
        objects: vec![PostClassicTraversalPrintObject {
            predecessor: hierarchy,
            records: traversal_records,
        }],
    };
    let horizontal = PreparedPostHorizontalShellPropagation {
        predecessor: Box::new(traversal),
        objects: vec![PreparedSurfaceTypeObject {
            records: surface_records,
        }],
    };
    let top_surfaces = top_surfaces::extract(&horizontal);
    let object_spacings = horizontal
        .objects
        .iter()
        .enumerate()
        .map(|(object_index, surface)| {
            let traversal = &horizontal.predecessor;
            let prelude = &traversal.objects[object_index]
                .predecessor
                .predecessor
                .predecessor
                .predecessor
                .object;
            let (plan, _, _) = prelude.as_parts().0.as_parts().0.as_parts();
            fill_entities::adaptive::object_spacings(
                traversal,
                prelude,
                &surface.records,
                plan.layers.len(),
            )
        })
        .collect();
    let external = PreparedPostExternalSurfaces::from_loaded(horizontal, object_spacings);
    let bridged = PreparedPostBridgeOverInfill {
        predecessor: external,
        lightning_generators: vec![None],
        adaptive_infill_fields: vec![Default::default()],
    };
    let combined = PreparedPostInfillCombination {
        predecessor: bridged,
    };
    let filled = fill_entities::PreparedPostFillEntities {
        predecessor: combined,
        objects: vec![fill_layers],
    };
    let islands = extrusion_islands::prepare(filled);
    let mut ordered = island_print_order::prepare(islands, top_surfaces);
    ordered.support_layers = vec![build_support_layers(&object)];
    ordered.curled_lines = vec![Vec::new()];
    shared::expand_island_order(&mut ordered, context.reuses_shared_clone_geometry());
    Ok(ordered)
}
