use crate::{
    ExtrusionRole, SliceError, SlicerContext,
    plugin::{HookEdit, HookInput, PluginError, SlicingPipelineStep},
    project_slice::{
        fill_entities::{FillExtrusionEntity, LayerFillEntities, PreparedPostFillEntities},
        layers::PlannedLayer,
        perimeters::classic::{
            entity_collections::ExtrusionEntity,
            gap_extrusion::GapFillEntity,
            materialize::{ExtrusionPath, Point3},
        },
    },
};

/// One print object's paths changed by Z contouring, before support generation.
pub struct ContouredPaths<'a> {
    /// Print object index in this slice, shared by its placed instances.
    pub object: usize,
    /// Millimeters per integer coordinate unit in the object's local frame.
    pub coordinate_scale: f64,
    pub paths: &'a [ContouredPath<'a>],
}

pub struct ContouredPath<'a> {
    pub layer: usize,
    pub region: usize,
    pub print_z: f64,
    pub layer_height: f64,
    pub role: ExtrusionRole,
    pub width: f32,
    pub height: f32,
    pub mm3_per_mm: f64,
    points: &'a [Point3],
}

impl ContouredPath<'_> {
    /// Object-local integer XY and signed Z offset from the nominal print plane.
    pub fn points(&self) -> impl ExactSizeIterator<Item = [i64; 3]> + '_ {
        self.points.iter().map(|point| [point.x, point.y, point.z])
    }
}

pub(in crate::project_slice) fn observe(
    prepared: &PreparedPostFillEntities,
    context: &mut SlicerContext<'_>,
) -> Result<(), SliceError> {
    let step = SlicingPipelineStep::Contouring;
    if !context.uses_plugin_step(step) {
        return Ok(());
    }
    let external = &prepared.predecessor.predecessor.predecessor;
    let traversal = &external.predecessor.predecessor;
    for (object, layers) in prepared.objects.iter().enumerate() {
        context.check_canceled()?;
        let (resolved, _) = traversal.print_object_config(object);
        if !resolved
            .all_regions
            .iter()
            .any(|region| region.zaa_enabled.0)
        {
            continue;
        }
        let prelude = &traversal.objects[object]
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .object;
        let (plan, _, _) = prelude.as_parts().0.as_parts().0.as_parts();
        let mut paths = Vec::new();
        for (index, (layer, planned)) in layers.iter().zip(&plan.layers).enumerate().skip(1) {
            context.check_canceled()?;
            project_layer(layer, index, planned, &mut paths);
        }
        context.run_plugin_step(step, |hook, options| {
            let input = HookInput::Contouring(ContouredPaths {
                object,
                coordinate_scale: traversal.scale.factor(),
                paths: &paths,
            });
            match hook.run(input, options)? {
                HookEdit::Unchanged => Ok(()),
                HookEdit::ReplaceSlices(_)
                | HookEdit::ReplacePreparedFill(_)
                | HookEdit::ReplacePerimeters(_)
                | HookEdit::ReplaceGCode(_) => Err(PluginError::InvalidEdit(
                    "contouring observation does not accept edits",
                )),
            }
        })?;
    }
    Ok(())
}

type Location<'a> = (usize, usize, &'a PlannedLayer);

fn project_layer<'a>(
    layer: &'a LayerFillEntities,
    index: usize,
    planned: &PlannedLayer,
    paths: &mut Vec<ContouredPath<'a>>,
) {
    for (region, range) in &layer.collection_ranges {
        let location = (index, *region, planned);
        let entities = layer.collections[range.clone()]
            .iter()
            .flat_map(|collection| &collection.entities);
        for entity in entities {
            project_fill(paths, entity, location);
        }
    }
    for (region, range) in layer.perimeter_ranges.iter().enumerate() {
        let location = (index, region, planned);
        let entities = layer.perimeters[range.clone()]
            .iter()
            .flat_map(|collection| &collection.entities);
        for entity in entities {
            let leaves = match entity {
                ExtrusionEntity::Path(path) => std::slice::from_ref(path),
                ExtrusionEntity::Loop(loop_) => &loop_.extrusion_loop.paths,
                ExtrusionEntity::MultiPath(multi) => &multi.paths,
            };
            project_materialized_paths(paths, leaves, location);
        }
    }
}

fn project_fill<'a>(
    paths: &mut Vec<ContouredPath<'a>>,
    entity: &'a FillExtrusionEntity,
    location: Location<'_>,
) {
    match entity {
        FillExtrusionEntity::Path(path) | FillExtrusionEntity::Oriented(path)
            if path.z_contoured =>
        {
            paths.push(project_path(
                location,
                (path.role, path.width, path.height, path.mm3_per_mm),
                &path.polyline.points,
            ))
        }
        FillExtrusionEntity::Path(_) | FillExtrusionEntity::Oriented(_) => {}
        FillExtrusionEntity::VariableWidth(gap) => {
            let leaves = match gap {
                GapFillEntity::Path(path) => std::slice::from_ref(path),
                GapFillEntity::Loop(paths) => paths,
            };
            project_materialized_paths(paths, leaves, location);
        }
    }
}

fn project_materialized_paths<'a>(
    paths: &mut Vec<ContouredPath<'a>>,
    leaves: &'a [ExtrusionPath],
    location: Location<'_>,
) {
    use crate::project_slice::perimeters::classic::materialize::ZKind;
    paths.extend(
        leaves
            .iter()
            .filter(|path| path.z_kind == Some(ZKind::Contoured))
            .map(|path| {
                project_path(
                    location,
                    (path.role.into(), path.width, path.height, path.mm3_per_mm),
                    &path.polyline.points,
                )
            }),
    );
}

fn project_path<'a>(
    (layer, region, planned): Location<'_>,
    (role, width, height, mm3_per_mm): (ExtrusionRole, f32, f32, f64),
    points: &'a [Point3],
) -> ContouredPath<'a> {
    ContouredPath {
        layer,
        region,
        print_z: planned.print_z,
        layer_height: planned.height,
        role,
        width,
        height,
        mm3_per_mm,
        points,
    }
}
