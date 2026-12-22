//! Builds the emit predecessor chain directly from a loaded cache object.

mod helpers;
mod plate;
mod slot;

use crate::SliceError;
use crate::geometry::ExPolygon;
use crate::project::effective_config::types::ResolvedProjectObject;
use crate::project_slice::{
    compensation::RawFirstLayerGroup,
    extrusion_islands,
    fill_entities::LayerFillEntities,
    island_print_order,
    perimeters::classic::traversal::PostClassicTraversalPrintObject,
    prepare_infill::surface_type_detection::types::PreparedSurfaceTypeRecord,
    region_slices::{PostRegion, RegionLayer},
    support_material::InstalledSupportLayer,
};

use super::ConvertedObject;

pub(in crate::project_slice) use self::plate::build;
pub(in crate::project_slice) use self::slot::{SlotBuildInput, build_slot};

pub(in crate::project_slice) struct LoadedSlotEntries {
    pub(in crate::project_slice) traversal_object: PostClassicTraversalPrintObject,
    pub(in crate::project_slice) surface_records: Vec<Option<PreparedSurfaceTypeRecord>>,
    pub(in crate::project_slice) object_spacing:
        crate::project_slice::fill_entities::adaptive::ObjectSpacing,
    pub(in crate::project_slice) fill_layers: Vec<LayerFillEntities>,
    pub(in crate::project_slice) island_layers: Vec<extrusion_islands::LayerExtrusionIslands>,
    pub(in crate::project_slice) ordered_layers: Vec<island_print_order::OrderedExtrusionLayer>,
    pub(in crate::project_slice) support_layers: Vec<InstalledSupportLayer>,
    pub(in crate::project_slice) top_surfaces: Vec<Vec<ExPolygon>>,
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
