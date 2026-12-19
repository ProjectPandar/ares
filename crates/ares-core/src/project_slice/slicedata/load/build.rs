//! Builds the emit predecessor chain directly from a loaded cache object.

mod helpers;

use crate::SliceError;
use crate::geometry::ExPolygon;
use crate::project::effective_config::types::ResolvedProjectObject;
use crate::project_slice::{
    compensation::{PostCompensationPrintObject, PreparedPostCompensation, RawFirstLayerGroup},
    extrusion_islands, fill_entities,
    fill_entities::LayerFillEntities,
    island_print_order,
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
        surface_type_detection::{PreparedSurfaceTypeObject, types::PreparedSurfaceTypeRecord},
    },
    region_slices::{PostRegion, PostRegionPrintObject, RegionLayer},
    shared,
    support_material::InstalledSupportLayer,
    top_surfaces,
};

use self::helpers::{prelude_record, traversal_record};
use super::{ConvertedObject, LoadedPlateState};

pub(super) fn build(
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
        resolved,
        config_block,
        scale,
        objects: vec![compensated],
        validation_warnings,
        reuse_shared: context.reuses_shared_clone_geometry(),
        loaded: None,
    };
    let inputs = perimeters::finish_post_perimeter_inputs(compensated)?;
    context.report_validation_warnings(&inputs.validation_warnings);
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

type LayerRawSlices = Vec<ExPolygon>;
type RegionRawSlices = Vec<LayerRawSlices>;
type RawSlices = Vec<RegionRawSlices>;
type BuiltRegions = (Vec<PostRegion>, RawSlices);

fn build_regions(
    object: &ConvertedObject,
    resolved: &ResolvedProjectObject,
    layer_count: usize,
    region_count: usize,
    gradient_volume_ids: &[Option<usize>],
) -> Result<BuiltRegions, SliceError> {
    let mut raw_slices: RawSlices = vec![Vec::with_capacity(layer_count); region_count];
    let mut regions = Vec::with_capacity(region_count);
    for (region_index, options) in resolved.all_regions.iter().enumerate() {
        let mut layers = Vec::with_capacity(layer_count);
        for layer in &object.layers {
            let source = layer.layer_regions.get(region_index).ok_or_else(|| {
                SliceError::SliceData(super::super::error::SliceDataError::MissingField(
                    "layer_regions".to_owned(),
                ))
            })?;
            raw_slices[region_index].push(source.raw_slices.clone());
            layers.push(RegionLayer {
                surfaces: source.slices.clone(),
            });
        }
        regions.push(PostRegion {
            id: region_index,
            options: options.clone(),
            gradient_volume_id: gradient_volume_ids.get(region_index).copied().flatten(),
            layers,
        });
    }
    Ok((regions, raw_slices))
}

fn build_support_layers(object: &ConvertedObject) -> Vec<InstalledSupportLayer> {
    object
        .support_layers
        .iter()
        .map(|layer| InstalledSupportLayer {
            id: layer.layer_id,
            inner_tree: layer.inner_tree,
            interface_id: layer.interface_id,
            print_z: layer.print_z,
            height: layer.height,
            slice_z: layer.slice_z,
            slices: layer.slices.clone(),
            support_islands: layer.support_islands.clone(),
            tree_base_areas: None,
            support_fills: layer.support_fills.clone(),
        })
        .collect()
}

fn build_first_layer_groups(
    object: &ConvertedObject,
    source: &crate::ProjectObject,
) -> Result<Vec<RawFirstLayerGroup>, SliceError> {
    let mut groups = Vec::with_capacity(object.first_layer_groups.len());
    for (group_index, group) in object.first_layer_groups.iter().enumerate() {
        if group
            .volume_ids
            .iter()
            .any(|&index| index >= source.volumes().len())
        {
            return Err(SliceError::UnsupportedProjectFeature(format!(
                "slicedata field 'first_layer_groups[{group_index}].volume_ids' index is \
                 outside the target volume count {} (Print.cpp:7086-7099)",
                source.volumes().len()
            )));
        }
        // `Brim.cpp:544`: a group that resolves to no model volume is skipped.
        if group.volume_ids.is_empty() {
            continue;
        }
        groups.push(RawFirstLayerGroup {
            group_id: group.group_id,
            volume_ids: group.volume_ids.clone(),
            slices: group.slices.clone(),
        });
    }
    Ok(groups)
}

fn build_surface_records(
    object: &ConvertedObject,
    input: &crate::project_slice::perimeters::types::PostPerimeterInputPrintObject,
    layer_count: usize,
    region_count: usize,
) -> Result<Vec<Option<PreparedSurfaceTypeRecord>>, SliceError> {
    let mut records = Vec::with_capacity(region_count * layer_count);
    for region_index in 0..region_count {
        for layer_index in 0..layer_count {
            let slot = region_index * layer_count + layer_index;
            if input.records.get(slot).is_none_or(Option::is_none) {
                records.push(None);
                continue;
            }
            let region = object
                .layers
                .get(layer_index)
                .and_then(|layer| layer.layer_regions.get(region_index))
                .ok_or_else(|| {
                    SliceError::SliceData(super::super::error::SliceDataError::MissingField(
                        "layer_regions".to_owned(),
                    ))
                })?;
            records.push(Some(PreparedSurfaceTypeRecord {
                perimeters: region.perimeters.clone(),
                thin_fills: region.thin_fills.clone(),
                slices: region.slices.clone(),
                fill_surfaces: region.fill_surfaces.clone(),
                fill_expolygons: region.fill_expolygons.clone(),
                fill_no_overlap_expolygons: region.fill_no_overlap_expolygons.clone(),
            }));
        }
    }
    Ok(records)
}

fn build_fill_layers(object: &ConvertedObject, layer_count: usize) -> Vec<LayerFillEntities> {
    let mut layers = Vec::with_capacity(layer_count);
    for layer in &object.layers {
        let mut entities = LayerFillEntities::default();
        for (region_index, region) in layer.layer_regions.iter().enumerate() {
            let start = entities.perimeters.len();
            entities.perimeters.extend(region.perimeters.clone());
            entities
                .perimeter_ranges
                .push(start..entities.perimeters.len());
            let start = entities.collections.len();
            entities.collections.extend(region.fills.clone());
            entities
                .collection_ranges
                .push((region_index, start..entities.collections.len()));
            let start = entities.thin_fills.len();
            // Native G-code walks `fills` only; loaded `thin_fills` is not emitted.
            entities
                .thin_fill_ranges
                .push(start..entities.thin_fills.len());
        }
        layers.push(entities);
    }
    layers
}
