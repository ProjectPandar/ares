use crate::{
    SliceError, SlicerContext,
    geometry::Polygon,
    plugin::{HookEdit, HookInput, PluginError, SlicingPipelineStep},
    project_slice::{
        layers::PlannedLayer, perimeters::classic::traversal::PreparedPostClassicTraversal,
    },
};

use super::{AutoLift, Layer, Object};

/// The completed lift-overhang detection result for one print object.
pub struct DetectedOverhangs<'a> {
    pub object: usize,
    /// Millimeters per integer XY unit.
    pub coordinate_scale: f64,
    planned: &'a [PlannedLayer],
    detected: &'a [Layer],
}

/// One nominal layer and its object-local integer XY polygon rings in detector order.
pub struct LiftOverhangLayer<'a> {
    pub id: usize,
    pub print_z: f64,
    pub polygons: &'a [Polygon],
}

impl DetectedOverhangs<'_> {
    /// Visits all nominal layers in print order, including layers without overhangs.
    pub fn layers(&self) -> impl ExactSizeIterator<Item = LiftOverhangLayer<'_>> + '_ {
        self.planned
            .iter()
            .zip(self.detected)
            .map(|(layer, detected)| LiftOverhangLayer {
                id: layer.id,
                print_z: layer.print_z,
                polygons: &detected.polygons,
            })
    }
}

impl AutoLift {
    pub(in crate::project_slice::gcode_emit) fn observe(
        &self,
        traversal: &PreparedPostClassicTraversal,
        context: &mut SlicerContext<'_>,
    ) -> Result<(), SliceError> {
        let step = SlicingPipelineStep::DetectOverhangsForLift;
        if !context.uses_plugin_step(step) {
            return Ok(());
        }
        for (object, source) in traversal.objects.iter().enumerate() {
            context.check_canceled()?;
            let observation;
            let result = if self.objects.is_empty() {
                // PrintObject.cpp:930–960 runs detection even without Auto Z-hop.
                use SliceError::InvalidInput;
                observation = Object::prepare(traversal, source, false)
                    .map_err(|err| InvalidInput(format!("auto lift geometry: {err:?}")))?;
                &observation
            } else {
                &self.objects[object]
            };
            context.run_plugin_step(step, |hook, options| {
                let input = HookInput::DetectOverhangsForLift(DetectedOverhangs {
                    object,
                    coordinate_scale: traversal.scale.factor(),
                    planned: source.physical_layers(),
                    detected: &result.layers,
                });
                match hook.run(input, options)? {
                    HookEdit::Unchanged => Ok(()),
                    HookEdit::ReplaceSlices(_)
                    | HookEdit::ReplacePreparedFill(_)
                    | HookEdit::ReplacePerimeters(_)
                    | HookEdit::ReplaceGCode(_) => Err(PluginError::InvalidEdit(
                        "lift-overhang observation does not accept edits",
                    )),
                }
            })?;
        }
        Ok(())
    }
}
