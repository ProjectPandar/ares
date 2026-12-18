//! Builds the emit predecessor chain directly from a loaded cache object.

mod helpers;

use crate::SliceError;
use crate::geometry::ExPolygon;
use crate::project::effective_config::types::ResolvedProjectObject;
use crate::project_slice::{
    compensation::{PostCompensationPrintObject, PreparedPostCompensation, RawBrimVolume},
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
    shared, top_surfaces,
};

use self::helpers::{prelude_record, traversal_record};
use super::super::model::{SliceDataFirstLayerGroup, SliceDataObject};
use super::{LoadedPlateState, convert};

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
    let volume_slices = build_brim_volumes(&object, source)?;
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
        .map(|layer| {
            layer
                .sliced_polygons
                .iter()
                .map(convert::expolygon)
                .collect::<Vec<ExPolygon>>()
        })
        .collect::<Vec<_>>();
    let post_regions = PostRegionPrintObject {
        plan: plan.clone(),
        volume_slices: Vec::new(),
        regions,
    };
    let compensated =
        PostCompensationPrintObject::from_loaded(post_regions, volume_slices, lslices, raw_slices);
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
    let fill_layers = build_fill_layers(&object, layer_count)?;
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
    ordered.support_layers = vec![Vec::new()];
    ordered.curled_lines = vec![Vec::new()];
    shared::expand_island_order(&mut ordered, context.reuses_shared_clone_geometry());
    Ok(ordered)
}

type LayerRawSlices = Vec<ExPolygon>;
type RegionRawSlices = Vec<LayerRawSlices>;
type RawSlices = Vec<RegionRawSlices>;
type BuiltRegions = (Vec<PostRegion>, RawSlices);

fn build_regions(
    object: &SliceDataObject,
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
            let surfaces = source
                .slices
                .iter()
                .map(convert::surface)
                .collect::<Result<Vec<_>, SliceError>>()?;
            raw_slices[region_index]
                .push(source.raw_slices.iter().map(convert::expolygon).collect());
            layers.push(RegionLayer { surfaces });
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

fn build_brim_volumes(
    object: &SliceDataObject,
    source: &crate::ProjectObject,
) -> Result<Vec<RawBrimVolume>, SliceError> {
    if object.first_layer_groups.is_empty() {
        return Ok(Vec::new());
    }
    let group: &SliceDataFirstLayerGroup = &object.first_layer_groups[0];
    let Some(&volume_id) = group.volume_ids.first() else {
        return Ok(Vec::new());
    };
    let Some(index) = source
        .volumes()
        .iter()
        .position(|volume| volume.id() as usize == volume_id)
    else {
        return Err(SliceError::UnsupportedProjectFeature(
            "slicedata field 'first_layer_groups.volume_ids' is not representable \
             (Print.cpp:7081-7102)"
                .to_owned(),
        ));
    };
    let volume = source.volumes().get(index).ok_or_else(|| {
        SliceError::UnsupportedProjectFeature(
            "slicedata field 'first_layer_groups.volume_ids' is not representable \
             (Print.cpp:7081-7102)"
                .to_owned(),
        )
    })?;
    Ok(vec![RawBrimVolume {
        source_volume_index: index,
        volume_type: volume.volume_type(),
        first_layer: group.slices.iter().map(convert::expolygon).collect(),
    }])
}

fn build_surface_records(
    object: &SliceDataObject,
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
                perimeters: convert::perimeters(&region.perimeters)?,
                thin_fills: convert::thin_fills(&region.thin_fills)?,
                slices: region
                    .slices
                    .iter()
                    .map(convert::surface)
                    .collect::<Result<Vec<_>, SliceError>>()?,
                fill_surfaces: region
                    .fill_surfaces
                    .iter()
                    .map(convert::surface)
                    .collect::<Result<Vec<_>, SliceError>>()?,
                fill_expolygons: region
                    .fill_expolygons
                    .iter()
                    .map(convert::expolygon)
                    .collect(),
                fill_no_overlap_expolygons: region
                    .fill_no_overlap_expolygons
                    .iter()
                    .map(convert::expolygon)
                    .collect(),
            }));
        }
    }
    Ok(records)
}

fn build_fill_layers(
    object: &SliceDataObject,
    layer_count: usize,
) -> Result<Vec<LayerFillEntities>, SliceError> {
    let mut layers = Vec::with_capacity(layer_count);
    for layer in &object.layers {
        let mut entities = LayerFillEntities::default();
        for (region_index, region) in layer.layer_regions.iter().enumerate() {
            let start = entities.perimeters.len();
            entities
                .perimeters
                .extend(convert::perimeters(&region.perimeters)?);
            entities
                .perimeter_ranges
                .push(start..entities.perimeters.len());
            let start = entities.collections.len();
            entities
                .collections
                .extend(convert::fill_collections(&region.fills)?);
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
    Ok(layers)
}
