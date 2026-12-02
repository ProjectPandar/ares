use crate::{
    SliceError, SlicerContext,
    plugin::{
        HookEdit, HookInput, PerimeterEdit, PerimeterPath, PluginError, PreparedPerimeters,
        SlicingPipelineStep,
    },
    project_slice::perimeters::{
        classic::{
            entity_collections::ExtrusionEntity,
            materialize::{ExtrusionPath, ExtrusionRole as WallRole},
        },
        layer_region::PreparedPostLayerRegionPerimeters,
    },
};

const STEP: SlicingPipelineStep = SlicingPipelineStep::Perimeters;

#[derive(Clone, Copy)]
struct PathLocation(usize, usize, usize, usize, usize, usize, f64);
struct PerimeterProjection<'a>(
    &'a [PerimeterPath],
    &'a [PathLocation],
    crate::geometry::CoordinateScale,
);

struct EntityEntry(ExtrusionEntity, Vec<usize>);
pub(super) fn run(
    context: &mut SlicerContext<'_>,
    prepared: &mut PreparedPostLayerRegionPerimeters,
    object_index: usize,
) -> Result<(), SliceError> {
    if !context.uses_plugin_step(STEP) {
        return Ok(());
    }
    let traversal = prepared.predecessor.as_classic();
    let scale = traversal.scale;
    let layer_z = {
        let input_object = &traversal.objects[object_index]
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .object;
        let (plan, _, _) = input_object.object.as_parts().0.as_parts();
        plan.layers
            .iter()
            .map(|layer| layer.print_z)
            .collect::<Vec<_>>()
    };
    let (paths, locations) = project(prepared, object_index, &layer_z, scale);
    let projection = PerimeterProjection(&paths, &locations, scale);
    context.run_plugin_step(STEP, |hook, options| {
        match hook.run(
            HookInput::Perimeters(PreparedPerimeters {
                object: object_index,
                coordinate_scale: scale.factor(),
                paths: projection.0,
            }),
            options,
        )? {
            HookEdit::Unchanged => Ok(()),
            HookEdit::ReplacePerimeters(edits) => {
                validate_edits(&projection, &edits)?;
                apply_edits(prepared, object_index, &projection, &edits)
            }
            HookEdit::ReplaceSlices(_)
            | HookEdit::ReplacePreparedFill(_)
            | HookEdit::ReplaceGCode(_) => Err(PluginError::InvalidEdit(
                "perimeter hook requires a perimeter replacement",
            )),
        }
    })
}
fn project(
    prepared: &PreparedPostLayerRegionPerimeters,
    object_index: usize,
    layer_z: &[f64],
    scale: crate::geometry::CoordinateScale,
) -> (Vec<PerimeterPath>, Vec<PathLocation>) {
    let mut paths = Vec::new();
    let mut locations = Vec::new();
    let object = &prepared.objects[object_index];
    let traversal = prepared.predecessor.as_classic();
    let input_object = &traversal.objects[object_index]
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .object;
    for (slot, record) in object.records.iter().enumerate() {
        let Some(record) = record else { continue };
        let input = traversal.objects[object_index].records[slot]
            .as_ref()
            .expect("materialized perimeter record retains its input");
        let z = layer_z[input.layer_id];
        let region = input_object.records[slot]
            .as_ref()
            .expect("materialized perimeter record retains its input")
            .current
            .region_index;
        for (collection_index, collection) in record.perimeters.iter().enumerate() {
            for (entity_index, entity) in collection.entities.iter().enumerate() {
                project_entity(
                    &mut paths,
                    &mut locations,
                    entity,
                    PathLocation(
                        slot,
                        collection_index,
                        entity_index,
                        0,
                        input.layer_id,
                        region,
                        z,
                    ),
                    scale,
                );
            }
        }
    }
    (paths, locations)
}
fn project_entity(
    paths: &mut Vec<PerimeterPath>,
    locations: &mut Vec<PathLocation>,
    entity: &ExtrusionEntity,
    projection: PathLocation,
    scale: crate::geometry::CoordinateScale,
) {
    let inset_index = (entity.inset_idx() >= 0).then_some(entity.inset_idx() as u32);
    for (subpath, path) in entity_paths(entity).iter().enumerate() {
        let id = paths.len();
        paths.push(PerimeterPath {
            id,
            layer: projection.4,
            region: projection.5,
            role: public_role(path.role),
            inset_index,
            z: projection.6 + scale.unscale(path.polyline.points[0].z),
            height: path.height,
            mm3_per_mm: path.mm3_per_mm,
            order: projection.2,
        });
        locations.push(PathLocation(
            projection.0,
            projection.1,
            projection.2,
            subpath,
            projection.4,
            projection.5,
            projection.6,
        ));
    }
}
fn entity_paths(entity: &ExtrusionEntity) -> &[ExtrusionPath] {
    match entity {
        ExtrusionEntity::Loop(loop_) => &loop_.extrusion_loop.paths,
        ExtrusionEntity::MultiPath(multi) => &multi.paths,
        ExtrusionEntity::Path(path) => std::slice::from_ref(path),
    }
}
fn path_mut(entity: &mut ExtrusionEntity, subpath: usize) -> &mut ExtrusionPath {
    entity_paths_mut(entity)
        .get_mut(subpath)
        .expect("path location points into its entity")
}
fn entity_paths_mut(entity: &mut ExtrusionEntity) -> &mut [ExtrusionPath] {
    match entity {
        ExtrusionEntity::Loop(loop_) => &mut loop_.extrusion_loop.paths,
        ExtrusionEntity::MultiPath(multi) => &mut multi.paths,
        ExtrusionEntity::Path(path) => std::slice::from_mut(path),
    }
}
fn validate_edits(
    projection: &PerimeterProjection<'_>,
    edits: &[PerimeterEdit],
) -> Result<(), PluginError> {
    let mut seen = vec![false; projection.0.len()];
    for edit in edits {
        let Some(path) = projection.0.get(edit.id) else {
            return Err(PluginError::InvalidEdit(
                "perimeter path identity is unknown",
            ));
        };
        if seen[edit.id] {
            return Err(PluginError::InvalidEdit(
                "perimeter path is edited more than once",
            ));
        }
        seen[edit.id] = true;
        if edit.z.is_some_and(|z| !z.is_finite()) {
            return Err(PluginError::InvalidEdit("perimeter z must be finite"));
        }
        if edit
            .height
            .is_some_and(|height| !height.is_finite() || height <= 0.0)
        {
            return Err(PluginError::InvalidEdit(
                "perimeter height must be positive and finite",
            ));
        }
        if edit
            .flow_multiplier
            .is_some_and(|flow| !flow.is_finite() || flow <= 0.0)
        {
            return Err(PluginError::InvalidEdit(
                "perimeter flow multiplier must be positive and finite",
            ));
        }
        if let Some(z) = edit.z
            && projection.2.checked_scale_rounded(z - path.z).is_none()
        {
            return Err(PluginError::InvalidEdit(
                "perimeter z is outside the coordinate range",
            ));
        }
        if let Some(order) = edit.order {
            let location = projection.1[edit.id];
            let entity_count = projection
                .1
                .iter()
                .filter(|candidate| candidate.0 == location.0 && candidate.1 == location.1)
                .map(|candidate| candidate.2)
                .max()
                .map_or(0, |entity| entity + 1);
            if order >= entity_count {
                return Err(PluginError::InvalidEdit(
                    "perimeter order is outside its collection",
                ));
            }
        }
    }
    Ok(())
}
fn apply_edits(
    prepared: &mut PreparedPostLayerRegionPerimeters,
    object_index: usize,
    projection: &PerimeterProjection<'_>,
    edits: &[PerimeterEdit],
) -> Result<(), PluginError> {
    for edit in edits {
        let location = projection.1[edit.id];
        let record = prepared.objects[object_index].records[location.0]
            .as_mut()
            .expect("validated perimeter path location exists");
        let path = path_mut(
            &mut record.perimeters[location.1].entities[location.2],
            location.3,
        );
        if let Some(z) = edit.z {
            let delta = projection
                .2
                .checked_scale_rounded(z - projection.0[edit.id].z)
                .expect("validated perimeter z is in range");
            for point in &mut path.polyline.points {
                point.z = delta;
            }
            path.z_contoured = true;
        }
        if let Some(height) = edit.height {
            path.height = height;
        }
        if edit.height.is_some() || edit.flow_multiplier.is_some() {
            path.mm3_per_mm = super::perimeters::flow::ordinary_volume(path.width, path.height)
                * edit.flow_multiplier.unwrap_or(1.0);
        }
    }
    reorder_and_duplicate(prepared, object_index, projection.1, edits);
    Ok(())
}
fn reorder_and_duplicate(
    prepared: &mut PreparedPostLayerRegionPerimeters,
    object_index: usize,
    locations: &[PathLocation],
    edits: &[PerimeterEdit],
) {
    for slot in 0..prepared.objects[object_index].records.len() {
        let Some(record) = prepared.objects[object_index].records[slot].as_mut() else {
            continue;
        };
        for collection_index in 0..record.perimeters.len() {
            let collection = &mut record.perimeters[collection_index];
            let mut entries = std::mem::take(&mut collection.entities)
                .into_iter()
                .enumerate()
                .map(|(entity_index, entity)| {
                    EntityEntry(
                        entity,
                        entity_ids(locations, slot, collection_index, entity_index),
                    )
                })
                .collect::<Vec<_>>();
            for edit in edits.iter().filter(|edit| edit.order.is_some()) {
                reorder_entry(&mut entries, edit);
            }
            for edit in edits.iter().filter(|edit| edit.duplicate) {
                duplicate_entry(&mut entries, edit, locations);
            }
            collection.entities = entries.into_iter().map(|entry| entry.0).collect();
        }
    }
}
fn entity_ids(
    locations: &[PathLocation],
    slot: usize,
    collection: usize,
    entity: usize,
) -> Vec<usize> {
    locations
        .iter()
        .enumerate()
        .filter(|(_, location)| (location.0, location.1, location.2) == (slot, collection, entity))
        .map(|(id, _)| id)
        .collect()
}
fn reorder_entry(entries: &mut Vec<EntityEntry>, edit: &PerimeterEdit) {
    let Some(index) = entries.iter().position(|entry| entry.1.contains(&edit.id)) else {
        return;
    };
    let entry = entries.remove(index);
    entries.insert(edit.order.expect("validated order"), entry);
}
fn duplicate_entry(
    entries: &mut Vec<EntityEntry>,
    edit: &PerimeterEdit,
    locations: &[PathLocation],
) {
    let Some(index) = entries.iter().position(|entry| entry.1.contains(&edit.id)) else {
        return;
    };
    let location = locations[edit.id];
    let entity = match &entries[index].0 {
        ExtrusionEntity::Loop(loop_) => ExtrusionEntity::Loop(loop_.clone()),
        ExtrusionEntity::MultiPath(multi) => ExtrusionEntity::Path(multi.paths[location.3].clone()),
        ExtrusionEntity::Path(path) => ExtrusionEntity::Path(path.clone()),
    };
    entries.push(EntityEntry(entity, Vec::new()));
}

fn public_role(role: WallRole) -> crate::ExtrusionRole {
    match role {
        WallRole::ExternalPerimeter => crate::ExtrusionRole::ExternalPerimeter,
        WallRole::Perimeter => crate::ExtrusionRole::Perimeter,
        WallRole::OverhangPerimeter => crate::ExtrusionRole::OverhangPerimeter,
        WallRole::GapFill => crate::ExtrusionRole::GapFill,
        WallRole::InternalInfill => crate::ExtrusionRole::InternalInfill,
        WallRole::SolidInfill => crate::ExtrusionRole::SolidInfill,
        WallRole::TopSolidInfill => crate::ExtrusionRole::TopSolidInfill,
        WallRole::BottomSurface => crate::ExtrusionRole::BottomSurface,
    }
}
