//! Representability validation for a parsed object-form cache payload.

use crate::ProjectObject;
use crate::SliceError;
use crate::geometry::ExPolygon;
use crate::project::effective_config::types::ResolvedProjectObject;
use crate::project_slice::{
    fill_entities::FillExtrusionCollection,
    parameters,
    perimeters::classic::{
        entity_collections::ExtrusionEntityCollection, gap_extrusion::GapFillEntity,
    },
    region_slices::RegionSurface,
    support_material::SupportExtrusionEntity,
};

use super::super::config_hash::region_config_hash;
use super::super::model::{SliceDataEntity, SliceDataExPolygon, SliceDataObject, SliceDataPath};
use super::convert;

pub(in crate::project_slice) struct ConvertedLayerRegion {
    pub(in crate::project_slice) slices: Vec<RegionSurface>,
    pub(in crate::project_slice) raw_slices: Vec<ExPolygon>,
    pub(in crate::project_slice) perimeters: Vec<ExtrusionEntityCollection>,
    pub(in crate::project_slice) fills: Vec<FillExtrusionCollection>,
    pub(in crate::project_slice) thin_fills: Vec<GapFillEntity>,
    pub(in crate::project_slice) fill_surfaces: Vec<RegionSurface>,
    pub(in crate::project_slice) fill_expolygons: Vec<ExPolygon>,
    pub(in crate::project_slice) fill_no_overlap_expolygons: Vec<ExPolygon>,
}

pub(in crate::project_slice) struct ConvertedLayer {
    pub(in crate::project_slice) layer_id: usize,
    pub(in crate::project_slice) height: f64,
    pub(in crate::project_slice) print_z: f64,
    pub(in crate::project_slice) slice_z: f64,
    pub(in crate::project_slice) sliced_polygons: Vec<ExPolygon>,
    pub(in crate::project_slice) layer_regions: Vec<ConvertedLayerRegion>,
}

pub(in crate::project_slice) struct ConvertedFirstLayerGroup {
    pub(in crate::project_slice) group_id: u64,
    pub(in crate::project_slice) volume_ids: Vec<usize>,
    pub(in crate::project_slice) slices: Vec<ExPolygon>,
}

pub(in crate::project_slice) struct ConvertedSupportLayer {
    pub(in crate::project_slice) layer_id: usize,
    pub(in crate::project_slice) print_z: f64,
    pub(in crate::project_slice) height: f64,
    pub(in crate::project_slice) slice_z: f64,
    pub(in crate::project_slice) interface_id: usize,
    pub(in crate::project_slice) inner_tree: bool,
    pub(in crate::project_slice) slices: Vec<ExPolygon>,
    pub(in crate::project_slice) support_islands: Vec<ExPolygon>,
    pub(in crate::project_slice) support_fills: Vec<SupportExtrusionEntity>,
}

pub(in crate::project_slice) struct ConvertedObject {
    pub(in crate::project_slice) layers: Vec<ConvertedLayer>,
    pub(in crate::project_slice) support_layers: Vec<ConvertedSupportLayer>,
    pub(in crate::project_slice) first_layer_groups: Vec<ConvertedFirstLayerGroup>,
}

fn unsupported(message: impl Into<String>) -> SliceError {
    SliceError::UnsupportedProjectFeature(message.into())
}

fn validate_expolygon(value: &SliceDataExPolygon, field: &str) -> Result<(), SliceError> {
    if value.contour.len() < 3 {
        return Err(unsupported(format!(
            "slicedata field '{field}' contains an ExPolygon contour with fewer than 3 points \
             (Print.cpp:6286-6300)"
        )));
    }
    if value.holes.iter().any(|hole| hole.len() < 3) {
        return Err(unsupported(format!(
            "slicedata field '{field}' contains an ExPolygon hole with fewer than 3 points \
             (Print.cpp:6286-6300)"
        )));
    }
    Ok(())
}

fn validate_paths(paths: &[SliceDataPath], field: &str) -> Result<(), SliceError> {
    if paths.is_empty() {
        return Err(unsupported(format!(
            "slicedata field '{field}' contains an entity with no paths (Print.cpp:6366-6430)"
        )));
    }
    if paths.iter().any(|path| path.polyline.is_empty()) {
        return Err(unsupported(format!(
            "slicedata field '{field}' contains an extrusion path with an empty polyline \
             (Print.cpp:6355-6364)"
        )));
    }
    Ok(())
}

fn validate_entity_paths(entity: &SliceDataEntity, field: &str) -> Result<(), SliceError> {
    match entity {
        SliceDataEntity::Path(paths)
        | SliceDataEntity::MultiPath(paths)
        | SliceDataEntity::Loop { paths, .. } => validate_paths(paths, field),
        SliceDataEntity::Collection { .. } => Ok(()),
    }
}

fn validate_perimeters(value: &SliceDataEntity) -> Result<(), SliceError> {
    let SliceDataEntity::Collection { entities, .. } = value else {
        return Ok(());
    };
    for inner in entities {
        let SliceDataEntity::Collection { entities, .. } = inner else {
            continue;
        };
        if entities.is_empty() {
            return Err(unsupported(
                "slicedata field 'perimeters.entities' contains an empty perimeter collection \
                 (Print.cpp:6400-6417)",
            ));
        }
        for entity in entities {
            validate_entity_paths(entity, "perimeters.entities")?;
        }
    }
    Ok(())
}

fn validate_fills(value: &SliceDataEntity) -> Result<(), SliceError> {
    let SliceDataEntity::Collection { entities, .. } = value else {
        return Ok(());
    };
    for inner in entities {
        let SliceDataEntity::Collection { entities, .. } = inner else {
            continue;
        };
        if entities.is_empty() {
            return Err(unsupported(
                "slicedata field 'fills.entities' contains an empty fill collection \
                 (Print.cpp:6517-6531)",
            ));
        }
        for entity in entities {
            validate_entity_paths(entity, "fills.entities")?;
        }
    }
    Ok(())
}

fn convert_surfaces(
    surfaces: &[super::super::model::SliceDataSurface],
    field: &str,
) -> Result<Vec<RegionSurface>, SliceError> {
    surfaces
        .iter()
        .map(|surface| {
            validate_expolygon(&surface.expolygon, field)?;
            convert::surface(surface)
        })
        .collect()
}

fn convert_expolygons(
    polygons: &[SliceDataExPolygon],
    field: &str,
) -> Result<Vec<ExPolygon>, SliceError> {
    polygons
        .iter()
        .map(|polygon| {
            validate_expolygon(polygon, field)?;
            Ok(convert::expolygon(polygon))
        })
        .collect()
}

fn convert_layer_region(
    region: &super::super::model::SliceDataLayerRegion,
    region_options: &crate::RegionOptions,
) -> Result<ConvertedLayerRegion, SliceError> {
    let slices = convert_surfaces(&region.slices, "slices[].expolygon")?;
    let raw_slices = convert_expolygons(&region.raw_slices, "raw_slices")?;
    let fill_surfaces = convert_surfaces(&region.fill_surfaces, "fill_surfaces[].expolygon")?;
    let fill_expolygons = convert_expolygons(&region.fill_expolygons, "fill_expolygons")?;
    let fill_no_overlap_expolygons = convert_expolygons(
        &region.fill_no_overlap_expolygons,
        "fill_no_overlap_expolygons",
    )?;
    let perimeters = convert::perimeters(&region.perimeters)?;
    validate_perimeters(&region.perimeters)?;
    let fills = convert::fill_collections(&region.fills, region_options)?;
    validate_fills(&region.fills)?;
    let thin_fills = convert::thin_fills(&region.thin_fills)?;
    Ok(ConvertedLayerRegion {
        slices,
        raw_slices,
        perimeters,
        fills,
        thin_fills,
        fill_surfaces,
        fill_expolygons,
        fill_no_overlap_expolygons,
    })
}

pub(super) fn validate(
    object: &SliceDataObject,
    source: &ProjectObject,
    resolved: &ResolvedProjectObject,
) -> Result<ConvertedObject, SliceError> {
    if object.layers.is_empty() {
        return Err(unsupported(
            "slicedata field 'layers' is empty; Native re-slices zero-layer cached objects \
             (Print.cpp:3382-3411, 7001-7048)",
        ));
    }
    let (base_raft_layers, interface_raft_layers) = parameters::raft_layer_split(&resolved.object);
    let raft_layers = base_raft_layers + interface_raft_layers;
    if raft_layers > 0 && object.support_layers.is_empty() {
        return Err(unsupported(
            "slicedata field 'support_layers' is empty while raft_layers is enabled; Native \
             marks support generation done for loaded objects and indexes seam-placer layer \
             state by layer.id() - raft_layers (Print.cpp:3557-3586, 7050-7068; \
             SeamPlacer.cpp:2328-2329)",
        ));
    }
    let region_count = resolved.all_regions.len();
    let expected_hashes = resolved
        .all_regions
        .iter()
        .map(region_config_hash)
        .collect::<Vec<_>>();
    let layer_limit = object.layers.len() + raft_layers;
    let mut layers = Vec::with_capacity(object.layers.len());
    for (layer_index, layer) in object.layers.iter().enumerate() {
        if layer.layer_id < raft_layers || layer.layer_id >= layer_limit {
            return Err(unsupported(format!(
                "slicedata field 'layers[{layer_index}].layer_id' value {} is outside the loaded \
                 layer count {} (raft offset {raft_layers}); Native stores the cached id and indexes \
                 seam-placer per-layer state by layer.id() - raft_layers without bounds checks \
                 (Print.cpp:7006, SeamPlacer.cpp:2328-2329)",
                layer.layer_id,
                object.layers.len()
            )));
        }
        if layer.height <= 0.0 {
            return Err(unsupported(format!(
                "slicedata field 'layers[{layer_index}].height' is non-positive \
                 (Print.cpp:7006)"
            )));
        }
        if layer.layer_regions.len() != region_count {
            return Err(unsupported(format!(
                "slicedata field 'layers[{layer_index}].layer_regions' has {} regions but the \
                 target resolves {region_count} (Print.cpp:7015-7032)",
                layer.layer_regions.len()
            )));
        }
        let sliced_polygons = convert_expolygons(&layer.sliced_polygons, "sliced_polygons")?;
        for polygon in &layer.overhang_polygons {
            validate_expolygon(polygon, "overhang_polygons")?;
        }
        let mut layer_regions = Vec::with_capacity(layer.layer_regions.len());
        for (region_index, region) in layer.layer_regions.iter().enumerate() {
            let expected = expected_hashes.get(region_index).copied();
            if expected != Some(region.config_hash) {
                return Err(unsupported(format!(
                    "slicedata field 'layers[{layer_index}].layer_regions[{region_index}].\
                     config_hash' does not match the resolved region order (Print.cpp:7015-7032)"
                )));
            }
            let Some(region_options) = resolved.all_regions.get(region_index) else {
                return Err(unsupported(format!(
                    "slicedata field 'layers[{layer_index}].layer_regions[{region_index}]' has no \
                     resolved region (Print.cpp:7015-7032)"
                )));
            };
            layer_regions.push(convert_layer_region(region, region_options)?);
        }
        layers.push(ConvertedLayer {
            layer_id: layer.layer_id,
            height: layer.height,
            print_z: layer.print_z,
            slice_z: layer.slice_z,
            sliced_polygons,
            layer_regions,
        });
    }
    let mut support_layers = Vec::with_capacity(object.support_layers.len());
    for (support_index, support) in object.support_layers.iter().enumerate() {
        let inner_tree = match support.support_type {
            0 => false,
            1 => true,
            kind => {
                return Err(unsupported(format!(
                    "slicedata field 'support_layers[{support_index}].support_type' value {kind} \
                     is not representable (Layer.hpp:297-300)"
                )));
            }
        };
        support_layers.push(ConvertedSupportLayer {
            layer_id: support.layer.layer_id,
            print_z: support.layer.print_z,
            height: support.layer.height,
            // `Print.cpp:7055-7056` / `PrintObject.cpp:1443-1446`: native
            // ignores the cached support slice_z and uses this constant.
            slice_z: -1.0,
            interface_id: support.interface_id,
            inner_tree,
            slices: convert_expolygons(
                &support.layer.sliced_polygons,
                "support_layers[].sliced_polygons",
            )?,
            support_islands: convert_expolygons(
                &support.support_islands,
                "support_layers[].support_islands",
            )?,
            support_fills: convert::support_fills(&support.support_fills)?,
        });
    }
    let mut first_layer_groups = Vec::with_capacity(object.first_layer_groups.len());
    for (group_index, group) in object.first_layer_groups.iter().enumerate() {
        if let Some(&index) = group
            .volume_ids
            .iter()
            .find(|&&index| index >= source.volumes().len())
        {
            return Err(unsupported(format!(
                "slicedata field 'first_layer_groups[{group_index}].volume_ids' index {index} \
                 is outside the target volume count {} (Print.cpp:7086-7099)",
                source.volumes().len()
            )));
        }
        first_layer_groups.push(ConvertedFirstLayerGroup {
            group_id: group.group_id,
            volume_ids: group.volume_ids.clone(),
            slices: convert_expolygons(&group.slices, "first_layer_groups[].slices")?,
        });
    }
    Ok(ConvertedObject {
        layers,
        support_layers,
        first_layer_groups,
    })
}
