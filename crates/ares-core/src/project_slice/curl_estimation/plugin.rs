use crate::{
    SliceError, SlicerContext,
    plugin::{HookEdit, HookInput, PluginError, SlicingPipelineStep},
    project_slice::{
        gcode_emit::motion::CurledLine, island_print_order::PreparedPostIslandPrintOrder,
        layers::PlannedLayer,
    },
};

/// One print object's curl estimates before path simplification.
pub struct CurledExtrusions<'a> {
    /// Print object index shared by its placed instances.
    pub object: usize,
    /// Millimeters per integer XY unit.
    pub coordinate_scale: f64,
    planned: &'a [PlannedLayer],
    estimates: &'a [Vec<CurledLine>],
}

/// The nominal layer and its stored curled lines in estimation order.
pub struct CurledLayer<'a> {
    pub id: usize,
    pub print_z: f64,
    pub lines: &'a [CurledLine],
}

impl CurledExtrusions<'_> {
    /// Visits physical layers in print order, including slots with no curled lines.
    pub fn layers(&self) -> impl ExactSizeIterator<Item = CurledLayer<'_>> + '_ {
        self.planned
            .iter()
            .zip(self.estimates)
            .map(|(layer, lines)| CurledLayer {
                id: layer.id,
                print_z: layer.print_z,
                lines,
            })
    }
}

pub(in crate::project_slice) fn observe(
    prepared: &PreparedPostIslandPrintOrder,
    context: &mut SlicerContext<'_>,
) -> Result<(), SliceError> {
    let step = SlicingPipelineStep::EstimateCurledExtrusions;
    if !context.uses_plugin_step(step) {
        return Ok(());
    }
    let traversal = &prepared
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor
        .predecessor;
    let coordinate_scale = traversal.scale.factor();
    for (object, estimates) in prepared.curled_lines.iter().enumerate() {
        if estimates.is_empty() {
            continue;
        }
        let planned = traversal.objects[object].physical_layers();
        context.run_plugin_step(step, |hook, options| {
            let input = HookInput::EstimateCurledExtrusions(CurledExtrusions {
                object,
                coordinate_scale,
                planned,
                estimates,
            });
            match hook.run(input, options)? {
                HookEdit::Unchanged => Ok(()),
                HookEdit::ReplaceSlices(_)
                | HookEdit::ReplacePreparedFill(_)
                | HookEdit::ReplacePerimeters(_)
                | HookEdit::ReplaceGCode(_) => Err(PluginError::InvalidEdit(
                    "curl estimation observation does not accept edits",
                )),
            }
        })?;
    }
    Ok(())
}
