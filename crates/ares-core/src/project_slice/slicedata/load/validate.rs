//! Representability validation for a parsed object-form cache payload.

use crate::ProjectObject;
use crate::SliceError;
use crate::project::effective_config::types::ResolvedProjectObject;

use super::super::config_hash::region_config_hash;
use super::super::model::{SliceDataEntity, SliceDataExPolygon, SliceDataObject, SliceDataPath};
use super::convert;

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

pub(super) fn validate(
    object: &SliceDataObject,
    source: &ProjectObject,
    resolved: &ResolvedProjectObject,
) -> Result<(), SliceError> {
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
    for (layer_index, layer) in object.layers.iter().enumerate() {
        if layer.layer_id != layer_index {
            return Err(unsupported(format!(
                "slicedata field 'layers[{layer_index}].layer_id' value {} does not match its \
                 loaded layer position; loaded ordering and layer-number semantics are indexed by \
                 position (Print.cpp:7006)",
                layer.layer_id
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
        for polygon in &layer.sliced_polygons {
            validate_expolygon(polygon, "sliced_polygons")?;
        }
        for polygon in &layer.overhang_polygons {
            validate_expolygon(polygon, "overhang_polygons")?;
        }
        for (region_index, region) in layer.layer_regions.iter().enumerate() {
            let expected = expected_hashes.get(region_index).copied();
            if expected != Some(region.config_hash) {
                return Err(unsupported(format!(
                    "slicedata field 'layers[{layer_index}].layer_regions[{region_index}].\
                     config_hash' does not match the resolved region order (Print.cpp:7015-7032)"
                )));
            }
            for polygon in &region.slices {
                validate_expolygon(&polygon.expolygon, "slices[].expolygon")?;
                let _ = convert::surface(polygon)?;
            }
            for polygon in &region.raw_slices {
                validate_expolygon(polygon, "raw_slices")?;
            }
            for polygon in &region.fill_surfaces {
                validate_expolygon(&polygon.expolygon, "fill_surfaces[].expolygon")?;
                let _ = convert::surface(polygon)?;
            }
            for polygon in &region.fill_expolygons {
                validate_expolygon(polygon, "fill_expolygons")?;
            }
            for polygon in &region.fill_no_overlap_expolygons {
                validate_expolygon(polygon, "fill_no_overlap_expolygons")?;
            }
            let _ = convert::perimeters(&region.perimeters)?;
            validate_perimeters(&region.perimeters)?;
            let _ = convert::fill_collections(&region.fills)?;
            validate_fills(&region.fills)?;
            let _ = convert::thin_fills(&region.thin_fills)?;
        }
    }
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
        for polygon in &group.slices {
            validate_expolygon(polygon, "first_layer_groups[].slices")?;
        }
    }
    Ok(())
}
