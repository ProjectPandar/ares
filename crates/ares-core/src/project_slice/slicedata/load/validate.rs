//! Representability validation for a parsed object-form cache payload.

use crate::ProjectObject;
use crate::SliceError;
use crate::geometry::ExPolygon;
use crate::project::effective_config::types::ResolvedProjectObject;
use crate::project_slice::{
    fill_entities::FillExtrusionCollection,
    perimeters::classic::{
        entity_collections::ExtrusionEntityCollection, gap_extrusion::GapFillEntity,
    },
    region_slices::RegionSurface,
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
    pub(in crate::project_slice) volume_ids: Vec<usize>,
    pub(in crate::project_slice) slices: Vec<ExPolygon>,
}

pub(in crate::project_slice) struct ConvertedObject {
    pub(in crate::project_slice) layers: Vec<ConvertedLayer>,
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
    let fills = convert::fill_collections(&region.fills)?;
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
    if resolved.object.raft_layers.0 > 0 {
        return Err(unsupported(
            "slicedata field 'support_layers' is empty while raft_layers is enabled; Native \
             marks support generation done for loaded objects (Print.cpp:3557-3586)",
        ));
    }
    let region_count = resolved.all_regions.len();
    let expected_hashes = resolved
        .all_regions
        .iter()
        .map(region_config_hash)
        .collect::<Vec<_>>();
    let mut layers = Vec::with_capacity(object.layers.len());
    for (layer_index, layer) in object.layers.iter().enumerate() {
        if layer.layer_id >= object.layers.len() {
            return Err(unsupported(format!(
                "slicedata field 'layers[{layer_index}].layer_id' value {} is outside the loaded \
                 layer count {}; Native stores the cached id and indexes seam-placer per-layer \
                 state by it without bounds checks (Print.cpp:7006, SeamPlacer.cpp:2328-2329)",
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
            layer_regions.push(convert_layer_region(region)?);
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
    let mut first_layer_groups = Vec::with_capacity(object.first_layer_groups.len());
    if !object.first_layer_groups.is_empty() {
        if source.volumes().len() != 1 || object.first_layer_groups.len() != 1 {
            return Err(unsupported(
                "slicedata field 'first_layer_groups' multi-volume or multiple groups \
                 is not representable (Print.cpp:7081-7102)",
            ));
        }
        let (Some(volume), Some(group)) =
            (source.volumes().first(), object.first_layer_groups.first())
        else {
            return Err(unsupported(
                "slicedata field 'first_layer_groups' is missing its target volume \
                 (Print.cpp:7081-7102)",
            ));
        };
        let volume_id = volume.id() as usize;
        if group.group_id != 0 || group.volume_ids.as_slice() != [volume_id] {
            return Err(unsupported(
                "slicedata field 'first_layer_groups' volume ordering or group id \
                 is not representable (Print.cpp:7081-7102)",
            ));
        }
        first_layer_groups.push(ConvertedFirstLayerGroup {
            volume_ids: group.volume_ids.clone(),
            slices: convert_expolygons(&group.slices, "first_layer_groups[].slices")?,
        });
    }
    Ok(ConvertedObject {
        layers,
        first_layer_groups,
    })
}
