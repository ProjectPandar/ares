use super::*;
use crate::plugin::{HookEdit, HookInput, PluginError, SlicingPipelineStep};

pub(in crate::project_slice) struct FinalAnalysis {
    limits: processor::ProcessorLimits,
    settings: Box<crate::ProjectSettings>,
    record_moves: bool,
}

impl FinalAnalysis {
    pub(in crate::project_slice) fn process(&self, text: String) -> crate::ProcessedGCode {
        let mut result = analyze_replacement(&text, self.limits, &self.settings, self.record_moves);
        result.result.extruder_colors = processor::extruder_colors(&self.settings.filament.gcode);
        result.into_processed(text.into_bytes())
    }
}

fn analyze_replacement(
    text: &str,
    limits: processor::ProcessorLimits,
    settings: &crate::ProjectSettings,
    record_moves: bool,
) -> crate::StreamedGCode {
    let config = limits.with_settings(settings).recording_moves(record_moves);
    let load_time = settings.printer.gcode.machine_load_filament_time.0;
    processor::analyze_final_gcode(text, load_time, &config)
}

pub(in crate::project_slice) fn final_gcode_replacement(
    pristine: &[u8],
    context: &mut crate::SlicerContext<'_>,
) -> Result<Option<String>, SliceError> {
    let mut replacement: Option<String> = None;
    context.run_plugin_step(SlicingPipelineStep::GCodePostProcess, |hook, options| {
        let current = replacement.as_ref().map_or(pristine, String::as_bytes);
        match hook.run(HookInput::GCodePostProcess(current), options)? {
            HookEdit::Unchanged => Ok(()),
            HookEdit::ReplaceGCode(bytes) => {
                let invalid_utf8 = PluginError::InvalidEdit("replacement G-code must be UTF-8");
                replacement = Some(String::from_utf8(bytes).map_err(|_| invalid_utf8)?);
                Ok(())
            }
            HookEdit::ReplaceSlices(_)
            | HookEdit::ReplacePreparedFill(_)
            | HookEdit::ReplacePerimeters(_) => Err(PluginError::InvalidEdit(
                "final G-code hook requires a G-code replacement",
            )),
        }
    })?;
    context.check_canceled()?;
    Ok(replacement)
}

pub(super) fn finish_to_sink(
    output: Vec<u8>,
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
    let settings = &traversal.resolved.views.full;
    if !state.failed_templates.is_empty() {
        // Native already processed the emitted lines before throwing (GCode.cpp:2963–2968).
        if let Some(report) = context.invalid_tool {
            processor::filament_change::report_failed_export(&output, settings, report);
        }
        return Err(template_failure::from_failed_templates(
            &state.failed_templates,
            traversal,
        ));
    }
    let nozzle_counts = super::tool_ordering::nozzle_count(traversal);
    let load_time = settings.printer.gcode.machine_load_filament_time.0;
    let post_process = (true, load_time);
    let limits = processor::ProcessorLimits::from_traversal(traversal, state.tags.is_bbl());
    let mut config = limits
        .with_settings(settings)
        .writer_extruders(state.extruders.ids().to_vec())
        .tower_statistics(tower_statistics)
        .recording_moves(record_moves)
        .mass_locator(record_moves.then(|| super::object_mass::Locator::new(traversal)))
        .pre_heating(traversal.resolved.views.runtime_gcode.enable_pre_heating.0)
        .nozzle_groups(nozzle_groups)
        .nozzle_counts(&nozzle_counts);
    config.invalid_tool = context.invalid_tool;
    let step = SlicingPipelineStep::GCodePostProcess;
    if let Some(capture) = context.export_capture.as_deref_mut() {
        capture.analysis = Some(FinalAnalysis {
            limits,
            settings: Box::new(settings.clone()),
            record_moves,
        });
    }
    let mut result = if context.export_capture.is_none() && context.uses_plugin_step(step) {
        // `GUI/PostProcessor.cpp:266–331,502–510` edits the completed export
        // on a working file. Stage the bytes until all selected hooks succeed.
        let mut pristine = Vec::new();
        let mut result = processor::process_to_sink(
            output,
            post_process,
            &config,
            Some(traversal),
            &mut pristine,
        )?;
        let gcode = if let Some(text) = final_gcode_replacement(&pristine, context)? {
            result = analyze_replacement(&text, limits, settings, record_moves);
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
        processor::process_to_sink(output, post_process, &config, Some(traversal), sink)?
    };
    result.result.extruder_colors = processor::extruder_colors(&settings.filament.gcode);
    Ok(result)
}
