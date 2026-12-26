use std::collections::{BTreeMap, BTreeSet};

use super::{PathLocation, path_mut};
use crate::{
    geometry::CoordinateScale,
    plugin::{PerimeterCopy, PerimeterEdit, PluginError},
    project_slice::perimeters::{
        classic::{
            entity_collections::ExtrusionEntity,
            materialize::{ExtrusionPath, ZKind},
        },
        flow::ordinary_volume,
        layer_region::PreparedPostLayerRegionPerimeters,
    },
};

pub(super) fn apply(
    prepared: &mut PreparedPostLayerRegionPerimeters,
    object: usize,
    locations: &[PathLocation],
    scale: CoordinateScale,
    edits: Vec<PerimeterEdit>,
) -> Result<(), PluginError> {
    let mut seen = BTreeSet::new();
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for edit in edits {
        let Some(&location) = locations.get(edit.id) else {
            return Err(PluginError::InvalidEdit(
                "perimeter path identity is unknown",
            ));
        };
        if !seen.insert(edit.id) {
            return Err(PluginError::InvalidEdit(
                "perimeter path is edited more than once",
            ));
        }
        let PathLocation(record, collection, ..) = location;
        groups
            .entry((record, collection))
            .or_default()
            .push((location, edit));
    }

    let records = &mut prepared.objects[object].records;
    let mut replacements = Vec::with_capacity(groups.len());
    for ((record, collection), edits) in groups {
        let source = &records[record]
            .as_ref()
            .expect("projected record exists")
            .perimeters[collection]
            .entities;
        replacements.push((record, collection, revise(source, edits, scale)?));
    }
    for (record, collection, entities) in replacements {
        records[record]
            .as_mut()
            .expect("projected record exists")
            .perimeters[collection]
            .entities = entities;
    }
    Ok(())
}

fn revise(
    source: &[ExtrusionEntity],
    edits: Vec<(PathLocation, PerimeterEdit)>,
    scale: CoordinateScale,
) -> Result<Vec<ExtrusionEntity>, PluginError> {
    let mut originals = source.to_vec();
    let mut positions = vec![None; originals.len()];
    let mut copies = Vec::new();
    let mut copied_loops = BTreeSet::new();
    for (PathLocation(_, _, entity, subpath, _, _, nominal_z), edit) in edits {
        if let Some(order) = edit.order
            && positions[entity].replace(order).is_some()
        {
            return Err(PluginError::InvalidEdit(
                "perimeter entity order is edited more than once",
            ));
        }
        if let Some(request) = edit.duplicate {
            let original = &source[entity];
            if original.is_loop() && !copied_loops.insert(entity) {
                return Err(PluginError::InvalidEdit(
                    "perimeter loop is copied more than once",
                ));
            }
            let copy = make_copy(original, subpath, nominal_z, scale, &request)?;
            copies.push((Some(request.order), copy));
        }
        edit_path(
            path_mut(&mut originals[entity], subpath),
            (edit.z, edit.height, edit.flow_multiplier),
            nominal_z,
            scale,
        )?;
    }
    let len = originals.len() + copies.len();
    arrange(len, positions.into_iter().zip(originals).chain(copies))
}

fn arrange(
    count: usize,
    entries: impl Iterator<Item = (Option<usize>, ExtrusionEntity)>,
) -> Result<Vec<ExtrusionEntity>, PluginError> {
    let mut slots = vec![None; count];
    let mut unpositioned = Vec::new();
    for (order, entity) in entries {
        if let Some(order) = order {
            let slot = slots.get_mut(order).ok_or(PluginError::InvalidEdit(
                "perimeter order is outside its collection",
            ))?;
            if slot.replace(entity).is_some() {
                return Err(PluginError::InvalidEdit("perimeter positions conflict"));
            }
        } else {
            unpositioned.push(entity);
        }
    }
    let mut remaining = unpositioned.into_iter();
    Ok(slots
        .into_iter()
        .map(|slot| {
            slot.unwrap_or_else(|| {
                remaining
                    .next()
                    .expect("one unpositioned entity per empty slot")
            })
        })
        .collect())
}

fn make_copy(
    source: &ExtrusionEntity,
    subpath: usize,
    nominal_z: f64,
    scale: CoordinateScale,
    request: &PerimeterCopy,
) -> Result<ExtrusionEntity, PluginError> {
    let mut copy = match source {
        ExtrusionEntity::Loop(_) | ExtrusionEntity::Path(_) => source.clone(),
        ExtrusionEntity::MultiPath(multi) => ExtrusionEntity::Path(multi.paths[subpath].clone()),
    };
    for path in super::entity_paths_mut(&mut copy) {
        edit_path(
            path,
            (request.z, request.height, request.flow_multiplier),
            nominal_z,
            scale,
        )?;
    }
    Ok(copy)
}

fn edit_path(
    path: &mut ExtrusionPath,
    (z, height, flow): (Option<f64>, Option<f32>, Option<f64>),
    nominal_z: f64,
    scale: CoordinateScale,
) -> Result<(), PluginError> {
    if let Some(z) = z {
        if !z.is_finite() || z <= 0.0 {
            return Err(PluginError::InvalidEdit(
                "perimeter z must be positive and finite",
            ));
        }
        let offset = scale
            .checked_scale_rounded(z - nominal_z)
            .ok_or(PluginError::InvalidEdit(
                "perimeter z is outside the coordinate range",
            ))?;
        for point in &mut path.polyline.points {
            point.z = offset;
        }
        path.polyline.fitting.clear();
        path.z_kind = Some(ZKind::Planar);
    }
    if let Some(height) = height {
        if !height.is_finite() || height <= 0.0 {
            return Err(PluginError::InvalidEdit(
                "perimeter height must be positive and finite",
            ));
        }
        path.height = height;
    }
    if height.is_some() || flow.is_some() {
        let flow = flow.unwrap_or(1.0);
        if !flow.is_finite() || flow <= 0.0 {
            return Err(PluginError::InvalidEdit(
                "perimeter flow multiplier must be positive and finite",
            ));
        }
        let volume = ordinary_volume(path.width, path.height) * flow;
        if !volume.is_finite() || volume <= 0.0 {
            return Err(PluginError::InvalidEdit(
                "perimeter volume must be positive and finite",
            ));
        }
        path.mm3_per_mm = volume;
    }
    Ok(())
}
