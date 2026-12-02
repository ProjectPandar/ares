use super::*;
use crate::plugin::{HookEdit, HookInput, PluginError, SlicingPipelineStep};

pub(super) fn finish_to_sink(
    mut output: Vec<u8>,
    state: &motion::EmitState,
    traversal: &PreparedPostClassicTraversal,
    (nozzle_groups, (record_moves, tower_statistics)): (
        &[tool_ordering::NozzleGroup],
        (bool, (f64, f64)),
    ),
    (context, sink): (&mut crate::SlicerContext<'_>, &mut dyn crate::GCodeSink),
) -> Result<crate::StreamedGCode, SliceError> {
    // Upstream throws after emit when any custom template failed
    // (`GCode.cpp:3637-3645` — `failed_templates` collected via
    // `placeholder_parser_process` `GCode.cpp:3920-3933`).
    if !state.failed_templates.is_empty() {
        return Err(template_failure::from_failed_templates(
            &state.failed_templates,
            traversal,
        ));
    }
    orchestration_header::finalize_layer_count(&mut output, traversal, state);
    let nozzle_counts = super::tool_ordering::nozzle_count(traversal);
    let settings = &traversal.resolved.views.full;
    let load_time = settings.printer.gcode.machine_load_filament_time.0;
    let progress = (!settings.printer.gcode.disable_m73.0, load_time);
    let config = processor::ProcessorLimits::from_traversal(traversal, state.tags.is_bbl())
        .with_settings(settings)
        .writer_extruders(state.extruders.ids().to_vec())
        .tower_statistics(tower_statistics)
        .recording_moves(record_moves)
        .mass_locator(record_moves.then(|| super::object_mass::Locator::new(traversal)))
        .pre_heating(traversal.resolved.views.runtime_gcode.enable_pre_heating.0)
        .nozzle_groups(nozzle_groups)
        .nozzle_counts(&nozzle_counts);
    let step = SlicingPipelineStep::GCodePostProcess;
    let mut result = if context.uses_plugin_step(step) {
        // `GUI/PostProcessor.cpp:266–331,502–510` edits the completed export
        // on a working file. Stage the bytes until all selected hooks succeed.
        let mut pristine = Vec::new();
        let mut result =
            processor::process_to_sink(output, progress, &config, Some(traversal), &mut pristine)?;
        let mut replacement: Option<String> = None;
        context.run_plugin_step(step, |hook, options| {
            let current = replacement
                .as_ref()
                .map_or(pristine.as_slice(), String::as_bytes);
            match hook.run(HookInput::GCodePostProcess(current), options)? {
                HookEdit::Unchanged => Ok(()),
                HookEdit::ReplaceGCode(bytes) => {
                    let invalid_utf8 = PluginError::InvalidEdit("replacement G-code must be UTF-8");
                    replacement = Some(String::from_utf8(bytes).map_err(|_| invalid_utf8)?);
                    pristine = Vec::new();
                    Ok(())
                }
                HookEdit::ReplaceSlices(_) | HookEdit::ReplacePreparedFill(_) => Err(
                    PluginError::InvalidEdit("final G-code hook requires a G-code replacement"),
                ),
            }
        })?;
        let gcode = if let Some(text) = replacement {
            result = processor::analyze_final_gcode(&text, load_time, &config.mass_locator(None));
            text.into_bytes()
        } else {
            pristine
        };
        context.check_canceled()?;
        sink.reserve_hint(gcode.len());
        for chunk in gcode.chunks(crate::GCODE_OUTPUT_BLOCK_SIZE) {
            sink.write_chunk(chunk)?;
        }
        sink.flush()?;
        result
    } else {
        processor::process_to_sink(output, progress, &config, Some(traversal), sink)?
    };
    result.result.extruder_colors = processor::extruder_colors(&settings.filament.gcode);
    Ok(result)
}
