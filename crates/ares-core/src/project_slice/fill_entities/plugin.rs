use crate::{
    ExtrusionRole, SliceError, SlicerContext,
    plugin::{HookEdit, HookInput, PluginError, SlicingPipelineStep},
    project_slice::{
        layers::PlannedLayer,
        perimeters::classic::{
            gap_extrusion::GapFillEntity,
            materialize::{Point3, Polyline3},
        },
        prepare_infill::{
            external_surfaces::PreparedPostExternalSurfaces,
            surface_type_detection::types::PreparedSurfaceTypeRecord,
        },
    },
};

use super::{FillExtrusionEntity, LayerFillEntities};

/// One print object's generated fill paths, before ironing and contouring.
pub struct GeneratedInfill<'a> {
    pub object: usize,
    /// Millimeters per coordinate unit in the object's local frame.
    pub coordinate_scale: f64,
    pub paths: &'a [InfillPath<'a>],
}

/// One print object's generated ironing paths, before simplification and contouring.
pub struct GeneratedIroning<'a> {
    pub object: usize,
    /// Millimeters per coordinate unit in the object's local frame.
    pub coordinate_scale: f64,
    pub paths: &'a [InfillPath<'a>],
}

/// A generated fill or ironing extrusion path.
pub struct InfillPath<'a> {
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

impl InfillPath<'_> {
    /// Object-local integer XY and Z offset from the nominal print plane.
    pub fn points(&self) -> impl ExactSizeIterator<Item = [i64; 3]> + '_ {
        self.points.iter().map(|point| [point.x, point.y, point.z])
    }
}

pub(super) fn observe(
    prepared: &PreparedPostExternalSurfaces,
    objects: &[Vec<LayerFillEntities>],
    context: &mut SlicerContext<'_>,
) -> Result<(), SliceError> {
    let traversal = &prepared.predecessor.predecessor;
    for (object_index, result) in objects.iter().enumerate() {
        context.check_canceled()?;
        let prelude = &traversal.objects[object_index]
            .predecessor
            .predecessor
            .predecessor
            .predecessor
            .object;
        let (plan, _, _) = prelude.as_parts().0.as_parts().0.as_parts();
        let records = &prepared.predecessor.objects[object_index].records;
        let paths = project_paths(result, &plan.layers, records);
        context.run_plugin_step(SlicingPipelineStep::Infill, |hook, options| {
            match hook.run(
                HookInput::Infill(GeneratedInfill {
                    object: object_index,
                    coordinate_scale: traversal.scale.factor(),
                    paths: &paths,
                }),
                options,
            )? {
                HookEdit::Unchanged => Ok(()),
                HookEdit::ReplaceSlices(_)
                | HookEdit::ReplacePreparedFill(_)
                | HookEdit::ReplacePerimeters(_)
                | HookEdit::ReplaceGCode(_) => Err(PluginError::InvalidEdit(
                    "infill observation does not accept edits",
                )),
            }
        })?;
    }
    Ok(())
}

pub(super) fn observe_ironing(
    prepared: &PreparedPostExternalSurfaces,
    object: usize,
    results: &[LayerFillEntities],
    range_starts: &[usize],
    context: &mut SlicerContext<'_>,
) -> Result<(), SliceError> {
    context.check_canceled()?;
    let traversal = &prepared.predecessor.predecessor;
    let prelude = &traversal.objects[object]
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .object;
    let (plan, _, _) = prelude.as_parts().0.as_parts().0.as_parts();
    let mut paths = Vec::new();
    for (index, (layer, fills)) in plan.layers.iter().zip(results).enumerate() {
        project_collections(&mut paths, fills, (index, layer), range_starts[index]);
    }
    context.run_plugin_step(SlicingPipelineStep::Ironing, |hook, options| {
        let input = HookInput::Ironing(GeneratedIroning {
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
                "ironing observation does not accept edits",
            )),
        }
    })
}

type Location<'a> = (usize, usize, &'a PlannedLayer);

fn project_paths<'a>(
    results: &'a [LayerFillEntities],
    layers: &[PlannedLayer],
    records: &'a [Option<PreparedSurfaceTypeRecord>],
) -> Vec<InfillPath<'a>> {
    let mut paths = Vec::new();
    for (index, (layer, fills)) in layers.iter().zip(results).enumerate() {
        project_collections(&mut paths, fills, (index, layer), 0);
        for (region, record) in records
            .iter()
            .skip(index)
            .step_by(results.len())
            .enumerate()
        {
            if let Some(record) = record {
                append_thin_fills(&mut paths, &record.thin_fills, (index, region, layer));
            }
        }
    }
    paths
}

fn project_collections<'a>(
    paths: &mut Vec<InfillPath<'a>>,
    fills: &'a LayerFillEntities,
    (layer_index, layer): (usize, &PlannedLayer),
    range_start: usize,
) {
    for (region, range) in &fills.collection_ranges[range_start..] {
        let location = (layer_index, *region, layer);
        let entities = fills.collections[range.clone()]
            .iter()
            .flat_map(|collection| &collection.entities);
        for entity in entities {
            match entity {
                FillExtrusionEntity::Path(path) | FillExtrusionEntity::Oriented(path) => paths
                    .push(project_path(
                        location,
                        (path.role, path.width, path.height, path.mm3_per_mm),
                        &path.polyline,
                    )),
                FillExtrusionEntity::VariableWidth(gap) => {
                    append_thin_fills(paths, std::slice::from_ref(gap), location);
                }
            }
        }
    }
}

fn append_thin_fills<'a>(
    paths: &mut Vec<InfillPath<'a>>,
    entities: &'a [GapFillEntity],
    location: Location<'_>,
) {
    for entity in entities {
        let leaves = match entity {
            GapFillEntity::Path(path) => std::slice::from_ref(path),
            GapFillEntity::Loop(paths) => paths,
        };
        paths.extend(leaves.iter().map(|path| {
            project_path(
                location,
                (path.role.into(), path.width, path.height, path.mm3_per_mm),
                &path.polyline,
            )
        }));
    }
}

fn project_path<'a>(
    (layer_index, region, layer): Location<'_>,
    (role, width, height, mm3_per_mm): (ExtrusionRole, f32, f32, f64),
    polyline: &'a Polyline3,
) -> InfillPath<'a> {
    InfillPath {
        layer: layer_index,
        region,
        print_z: layer.print_z,
        layer_height: layer.height,
        role,
        width,
        height,
        mm3_per_mm,
        points: &polyline.points,
    }
}
