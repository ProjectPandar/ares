//! Connector from the emission result to `gcode_processor::post_export`.

use super::super::PreparedPostClassicTraversal;
use crate::SliceError;
use crate::gcode_processor::{GCodeCheckResult, GCodeProcessorResult};

pub(super) fn finish(
    result: &mut GCodeProcessorResult,
    context: Option<(&PreparedPostClassicTraversal, &[usize])>,
    (limit_filament_maps, check): (Vec<u64>, &mut GCodeCheckResult),
) -> Result<(), SliceError> {
    result.limit_filament_maps = limit_filament_maps;
    if let Some((traversal, first_layer_filaments)) = context {
        let model_bbox = traversal.model_instances_bbox();
        crate::gcode_processor::post_export::finalize(
            result,
            crate::gcode_processor::post_export::Inputs {
                project: &traversal.project,
                settings: &traversal.resolved.views.full,
                first_layer_filaments,
                model_bbox,
            },
            check,
        )?;
    }
    Ok(())
}
