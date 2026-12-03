use super::InstalledSupportLayer;
use crate::{
    ExtrusionRole, SliceError, SlicerContext,
    geometry::ExPolygon,
    plugin::{HookEdit, HookInput, PluginError, SlicingPipelineStep},
    project_slice::{
        fill_entities::PreparedPostFillEntities, perimeters::classic::materialize::Point3,
    },
};

/// One print object's installed support layers before extrusion ordering and simplification.
pub struct InstalledSupport<'a> {
    /// Print object index in this slice, shared by its placed instances.
    pub object: usize,
    /// Millimeters per integer coordinate unit in the object's local frame.
    pub coordinate_scale: f64,
    pub layers: &'a [SupportLayerView<'a>],
}

pub struct SupportLayerView<'a> {
    pub id: usize,
    pub print_z: f64,
    pub height: f64,
    pub slices: &'a [ExPolygon],
    pub support_islands: &'a [ExPolygon],
    /// Path leaves in stored collection traversal order.
    pub paths: &'a [SupportPath<'a>],
}

pub struct SupportPath<'a> {
    pub role: ExtrusionRole,
    pub width: f32,
    pub height: f32,
    pub mm3_per_mm: f64,
    points: &'a [Point3],
}

impl SupportPath<'_> {
    /// Object-local integer XY and Z offset from the nominal print plane.
    pub fn points(&self) -> impl ExactSizeIterator<Item = [i64; 3]> + '_ {
        self.points.iter().map(|point| [point.x, point.y, point.z])
    }
}

pub(in crate::project_slice) fn observe(
    prepared: &PreparedPostFillEntities,
    installed: &[Vec<InstalledSupportLayer>],
    context: &mut SlicerContext<'_>,
) -> Result<(), SliceError> {
    let step = SlicingPipelineStep::SupportMaterial;
    if !context.uses_plugin_step(step) {
        return Ok(());
    }
    let horizontal = &prepared.predecessor.predecessor.predecessor.predecessor;
    let coordinate_scale = horizontal.predecessor.scale.factor();
    for (object, layers) in installed.iter().enumerate() {
        context.check_canceled()?;
        let mut paths = Vec::with_capacity(layers.len());
        for layer in layers {
            context.check_canceled()?;
            paths.push(project_paths(layer));
        }
        let layers: Vec<_> = layers
            .iter()
            .zip(&paths)
            .map(|(layer, paths)| SupportLayerView {
                id: layer.id,
                print_z: layer.print_z,
                height: layer.height,
                slices: &layer.slices,
                support_islands: &layer.support_islands,
                paths,
            })
            .collect();
        context.run_plugin_step(step, |hook, options| {
            let input = HookInput::SupportMaterial(InstalledSupport {
                object,
                coordinate_scale,
                layers: &layers,
            });
            match hook.run(input, options)? {
                HookEdit::Unchanged => Ok(()),
                HookEdit::ReplaceSlices(_)
                | HookEdit::ReplacePreparedFill(_)
                | HookEdit::ReplacePerimeters(_)
                | HookEdit::ReplaceGCode(_) => Err(PluginError::InvalidEdit(
                    "support material observation does not accept edits",
                )),
            }
        })?;
    }
    Ok(())
}

fn project_paths(layer: &InstalledSupportLayer) -> Vec<SupportPath<'_>> {
    let mut paths = Vec::with_capacity(layer.support_fills.len());
    for entity in &layer.support_fills {
        entity.for_each_path(&mut |path| {
            paths.push(SupportPath {
                role: path.role,
                width: path.width,
                height: path.height,
                mm3_per_mm: path.mm3_per_mm,
                points: &path.polyline.points,
            });
        });
    }
    paths
}
