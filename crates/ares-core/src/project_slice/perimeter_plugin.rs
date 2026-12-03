mod edits;

use crate::{
    SliceError, SlicerContext,
    plugin::{
        HookEdit, HookInput, PerimeterPath, PluginError, PreparedPerimeters, SlicingPipelineStep,
    },
    project_slice::perimeters::{
        classic::{entity_collections::ExtrusionEntity, materialize::ExtrusionPath},
        layer_region::PreparedPostLayerRegionPerimeters,
    },
};

const STEP: SlicingPipelineStep = SlicingPipelineStep::Perimeters;

#[derive(Clone, Copy)]
struct PathLocation(usize, usize, usize, usize, usize, usize, f64);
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
    context.run_plugin_step(STEP, |hook, options| {
        let (paths, locations) = project(prepared, object_index, &layer_z, scale);
        match hook.run(
            HookInput::Perimeters(PreparedPerimeters {
                object: object_index,
                coordinate_scale: scale.factor(),
                paths: &paths,
            }),
            options,
        )? {
            HookEdit::Unchanged => Ok(()),
            HookEdit::ReplacePerimeters(edits) => {
                edits::apply(prepared, object_index, &locations, scale, edits)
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
            role: path.role.into(),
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
