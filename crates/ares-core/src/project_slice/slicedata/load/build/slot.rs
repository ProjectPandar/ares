//! Builds one loaded geometry slot.

use crate::SliceError;
use crate::project::effective_config::types::{
    BoundedResolvedProjectConfig, ResolvedProjectObject,
};
use crate::project_slice::{
    compensation::PostCompensationPrintObject,
    extrusion_islands, island_print_order,
    layers::{PlannedLayer, PlannedPrintObject},
    perimeters::classic::{
        PostClassicPreludePrintObject, hierarchy::PostClassicHierarchyPrintObject,
        onion::PostClassicOnionPrintObject, top_split::PostClassicTopSplitPrintObject,
        traversal::PostClassicTraversalPrintObject,
    },
    prepare_infill::surface_type_detection::PreparedSurfaceTypeObject,
    region_slices::PostRegionPrintObject,
    shared, top_surfaces,
};

use super::super::ConvertedObject;
use super::helpers::{prelude_record, traversal_record};
use super::{
    LoadedSlotEntries, build_fill_layers, build_first_layer_groups, build_regions,
    build_support_layers, build_surface_records,
};

pub(in crate::project_slice) struct SlotBuildInput<'a> {
    pub(in crate::project_slice) project: &'a crate::Project,
    pub(in crate::project_slice) resolved: &'a BoundedResolvedProjectConfig,
    pub(in crate::project_slice) resolved_object: &'a ResolvedProjectObject,
    pub(in crate::project_slice) transform_index: usize,
    pub(in crate::project_slice) normal_plan: &'a PlannedPrintObject,
    pub(in crate::project_slice) object: &'a ConvertedObject,
    pub(in crate::project_slice) scale: crate::geometry::CoordinateScale,
    pub(in crate::project_slice) cancel: &'a crate::CancelToken,
}

pub(in crate::project_slice) fn build_slot(
    input: SlotBuildInput<'_>,
) -> Result<LoadedSlotEntries, SliceError> {
    let SlotBuildInput {
        project,
        resolved,
        resolved_object,
        transform_index,
        normal_plan,
        object,
        scale,
        cancel,
    } = input;
    let source = &project.objects()[resolved_object.source_object_index];
    let mut plan = normal_plan.clone();
    plan.source_object_index = resolved_object.source_object_index;
    plan.transform_index = transform_index;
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
    let first_layer_groups = build_first_layer_groups(object, source)?;
    let (regions, raw_slices) = build_regions(
        object,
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
    let mut local_plan = plan.clone();
    local_plan.transform_index = 0;
    let post_regions = PostRegionPrintObject {
        plan: local_plan,
        volume_slices: Vec::new(),
        regions,
    };
    let compensated = PostCompensationPrintObject::from_loaded(
        post_regions,
        first_layer_groups,
        lslices,
        raw_slices,
    );
    let mut filtered_object = resolved_object.clone();
    filtered_object.print_objects = vec![
        resolved_object
            .print_objects
            .get(transform_index)
            .cloned()
            .ok_or_else(|| {
                SliceError::InvalidInput("loaded transform index is out of range".to_owned())
            })?,
    ];
    let initial_layer_width = resolved.views.full.process.print.initial_layer_line_width;
    let nozzle_diameters = resolved.nozzle_diameters(&resolved.applied_filament_map);
    let spiral_mode = resolved.views.full.process.print.spiral_mode.0;
    let flows = crate::project_slice::perimeters::preflight::preflight_perimeter_flows(
        std::slice::from_ref(&compensated),
        std::slice::from_ref(&filtered_object),
        initial_layer_width,
        nozzle_diameters,
        false,
        cancel,
    )?;
    let input = crate::project_slice::perimeters::context::prepare_perimeter_contexts(
        vec![compensated],
        flows,
        std::slice::from_ref(&filtered_object),
        (
            spiral_mode,
            false,
            scale,
            &resolved.views.full.project.gcode.filament_map.0,
        ),
        cancel,
    )?
    .into_iter()
    .next()
    .ok_or_else(|| SliceError::InvalidInput("loaded slot has no perimeter input".to_owned()))?;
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
            object,
            scale,
            raft_layers,
        )?));
    }
    let surface_records = build_surface_records(object, &input, layer_count, region_count)?;
    let fill_layers = build_fill_layers(object, layer_count);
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
    let mut traversal_object = PostClassicTraversalPrintObject {
        predecessor: hierarchy,
        records: traversal_records,
    };
    shared::set_traversal_identity(
        &mut traversal_object,
        resolved_object.source_object_index,
        transform_index,
    );
    let surface_object = PreparedSurfaceTypeObject {
        records: surface_records.clone(),
    };
    let top_surfaces = top_surfaces::extract_one(&surface_object, &traversal_object);
    let object_spacing =
        crate::project_slice::fill_entities::adaptive::object_spacings_with_nozzles(
            nozzle_diameters.by_extruder,
            &traversal_object
                .predecessor
                .predecessor
                .predecessor
                .predecessor
                .object,
            &surface_records,
            layer_count,
        );
    let mut fill_layers = fill_layers;
    let capture_wiping =
        resolved_object.object.flush_into_infill.0 || resolved_object.object.flush_into_objects.0;
    let island_layers = extrusion_islands::prepare_loaded_layers(
        &mut fill_layers,
        &object
            .layers
            .iter()
            .map(|layer| layer.sliced_polygons.clone())
            .collect::<Vec<_>>(),
        scale,
        capture_wiping,
    );
    let infill_first = resolved_object
        .layer_candidates
        .first()
        .and_then(|layer| layer.model_parts.first())
        .is_some_and(|part| part.region.is_infill_first.0);
    let (ordered_layers, top_surfaces) = island_print_order::prepare_loaded_object(
        island_layers.clone(),
        top_surfaces,
        infill_first,
    );
    Ok(LoadedSlotEntries {
        traversal_object,
        surface_records,
        object_spacing,
        fill_layers,
        island_layers,
        ordered_layers,
        support_layers: build_support_layers(object),
        top_surfaces,
    })
}
