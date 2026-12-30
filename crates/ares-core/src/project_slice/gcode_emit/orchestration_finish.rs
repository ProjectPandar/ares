use super::*;
use crate::plugin::{HookEdit, HookInput, PluginError, SlicingPipelineStep};

pub(in crate::project_slice) struct FinalAnalysis {
    limits: processor::ProcessorLimits,
    settings: Box<crate::ProjectSettings>,
    record_moves: bool,
    prime_tower_outside: bool,
}

impl FinalAnalysis {
    pub(in crate::project_slice) fn process(&self, text: String) -> crate::ProcessedGCode {
        let mut result = analyze_replacement(&text, self.limits, &self.settings, self.record_moves);
        result.result.extruder_colors = processor::extruder_colors(&self.settings.filament.gcode);
        let mut output = result.into_processed(text.into_bytes());
        output.prime_tower_outside = self.prime_tower_outside;
        output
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

pub(super) struct TailInputs<'a> {
    pub(super) traversal: &'a PreparedPostClassicTraversal,
    pub(super) metadata: crate::GenerationMetadata,
    pub(super) first_layer_bounds: Option<footprint::FirstLayerBounds>,
    pub(super) max_layer_z: f64,
    pub(super) tail_layer_count: usize,
    pub(super) is_bbl: bool,
    pub(super) export_config: Option<&'a [u8]>,
}

pub(super) fn emit_tail(
    state: &mut motion::EmitState,
    inputs: TailInputs<'_>,
) -> Result<(Vec<u8>, (f64, f64)), SliceError> {
    let TailInputs {
        traversal,
        metadata,
        first_layer_bounds,
        max_layer_z,
        tail_layer_count,
        is_bbl,
        export_config,
    } = inputs;
    if state.contour_z_too_low {
        // GCode.cpp:7025/7233, OrcaSlicer.cpp:6286-6291: export failure, not config admission.
        let settings = &traversal.resolved.views.full;
        return Err(SliceError::Slicing {
            message: "GCode: very low z".to_owned(),
            plate_index: traversal.project.first_plate_id(),
            layer_height: f64::from(settings.process.object.layer_height.0 as f32),
            wall_loops: settings.process.region.wall_loops.0,
            sparse_infill_density: f64::from(
                settings.process.region.sparse_infill_density.0 as f32,
            ),
            export_started: true,
        });
    }
    let mut tail = Vec::with_capacity(4096);
    motion::retract_for_print_end(&mut tail, state);
    state.feedrate.check(traversal)?;
    motion::append_exclude_end(&mut tail, state);
    let end_position = (state.x, state.y, state.writer_z.unwrap_or(state.layer_z));
    finish::append(
        &mut tail,
        state,
        traversal,
        max_layer_z,
        finish::FinishContext {
            metadata,
            first_layer_bounds,
            position: end_position,
        },
    )?;
    super::progress::finish(
        &mut tail,
        state,
        traversal.resolved.views.full.printer.gcode.disable_m73.0,
    );
    if state.options.gcode_flavor == crate::GCodeFlavor::Machinekit {
        tail.extend_from_slice(b"M2 ; end of program\n");
    }
    machine::append_completion_controls(&mut tail, traversal, state);
    tail.extend_from_slice(super::processor::LAST_M73_TAG.as_bytes());
    tail.extend_from_slice(b"\n; EXECUTABLE_BLOCK_END\n\n");
    if !is_bbl && let Some(config) = export_config {
        tail.extend_from_slice(config);
    }
    let statistics = finish::append_filament_stats(&mut tail, traversal, state);
    finish::append_compatible_stats(
        &mut tail,
        traversal,
        &statistics,
        tail_layer_count,
        state.wipe_tower.as_ref().map_or_else(
            || state.initial_filaments.total_toolchanges(),
            wipe_tower::Integration::tool_changes,
        ),
    );
    tail.push(b'\n');
    Ok((tail, statistics.tower))
}

pub(super) fn build_processor_config<'a>(
    (is_bbl, writer_extruders, layered_group): (
        bool,
        Vec<usize>,
        Option<&'a tool_ordering::layered_group::LayeredNozzleGroupResult>,
    ),
    traversal: &'a PreparedPostClassicTraversal,
    nozzle_groups: &'a [tool_ordering::NozzleGroup],
    nozzle_counts: &'a [i64],
    record_moves: bool,
) -> Result<(processor::ProcessorLimits, processor::ProcessorConfig<'a>), SliceError> {
    let settings = &traversal.resolved.views.full;
    let limits = processor::ProcessorLimits::from_traversal(traversal, is_bbl);
    let mass_locator = if record_moves {
        Some(super::object_mass::Locator::new(traversal)?)
    } else {
        None
    };
    let config = limits
        .with_settings(settings)
        .retraction(processor::RetractionValues::from_gcode(
            &traversal.resolved.views.runtime_gcode,
        ))
        .writer_extruders(writer_extruders)
        .xy_offset({
            let (x, y) = traversal.project.plate_origin();
            [x, y]
        })
        .checking_printable_area()
        .recording_moves(record_moves)
        .mass_locator(mass_locator)
        .pre_heating(traversal.resolved.views.runtime_gcode.enable_pre_heating.0)
        .nozzle_groups(nozzle_groups)
        .layered_group(layered_group)
        .published_nozzle_map(
            traversal
                .resolved
                .published_maps
                .as_ref()
                .map(|maps| &maps.nozzles),
        )
        .nozzle_counts(nozzle_counts);
    Ok((limits, config))
}

pub(super) fn finish_to_sink<'a>(
    output: Vec<u8>,
    state: &motion::EmitState,
    traversal: &'a PreparedPostClassicTraversal,
    (limits, config, precomputed, hybrid): (
        processor::ProcessorLimits,
        &'a processor::ProcessorConfig<'a>,
        Option<processor::PrecomputedPass1<'a>>,
        &hybrid::HybridLookups,
    ),
    ((record_moves, tower_statistics), context, sink): (
        (bool, (f64, f64)),
        &mut crate::SlicerContext<'_>,
        &mut dyn crate::GCodeSink,
    ),
) -> Result<crate::StreamedGCode, SliceError> {
    let settings = &traversal.resolved.views.full;
    let load_time = settings.printer.gcode.machine_load_filament_time.0;
    let post_process = (
        true,
        load_time,
        tower_statistics,
        (
            state.total_seam_gap_distance,
            state.total_seam_scarf_distance,
        ),
    );
    let diagnostics = context
        .gcode_diagnostic
        .map(|report| hybrid::ExportDiagnostics {
            report,
            hybrid,
            tags: state.tags,
            layer: 0,
        });
    // `check_placeholder_parser_failed` (`GCode.cpp:5040`) throws for the templates collected
    // via `placeholder_parser_process` (`GCode.cpp:3920-3933`).
    if !state.failed_templates.is_empty() {
        // Native already processed the emitted lines before throwing (GCode.cpp:2963–2968).
        if let Some(diagnostics) = diagnostics {
            processor::filament_change::report_failed_export(&output, config, diagnostics);
        }
        return Err(template_failure::from_failed_templates(
            &state.failed_templates,
            (!state.stopped_by_template).then_some(output),
            traversal,
        ));
    }
    let prime_tower_outside = if context.gui_toolpath_outside_ok {
        match state.wipe_tower.as_ref() {
            Some(tower) => tower.outside_printable(traversal)?,
            None => false,
        }
    } else {
        false
    };
    let step = SlicingPipelineStep::GCodePostProcess;
    if let Some(capture) = context.export_capture.as_deref_mut() {
        capture.analysis = Some(FinalAnalysis {
            limits,
            settings: Box::new(settings.clone()),
            record_moves,
            prime_tower_outside,
        });
    }
    let mut result = if context.export_capture.is_none() && context.uses_plugin_step(step) {
        // `GUI/PostProcessor.cpp:266–331,502–510` edits the completed export
        // on a working file. Stage the bytes until all selected hooks succeed.
        let mut pristine = Vec::new();
        let mut result = processor::process_to_sink(
            output,
            post_process,
            config,
            (
                Some(traversal),
                precomputed,
                diagnostics,
                context.gui_toolpath_outside_ok,
                state.initial_filaments.first_layer_filaments(),
            ),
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
        processor::process_to_sink(
            output,
            post_process,
            config,
            (
                Some(traversal),
                precomputed,
                diagnostics,
                context.gui_toolpath_outside_ok,
                state.initial_filaments.first_layer_filaments(),
            ),
            sink,
        )?
    };
    result.result.extruder_colors = processor::extruder_colors(&settings.filament.gcode);
    result.prime_tower_outside = prime_tower_outside;
    if let Some(warning) = processor::exclusion_volume_result::export_warning(&result.result) {
        context.record_export_warning(warning);
    }
    result.validation_warnings = context.take_validation_warnings();
    Ok(result)
}

pub(super) fn finish_export(
    result: &mut crate::StreamedGCode,
    (state, traversal, metadata, first_layer_bounds, tower_statistics): (
        &motion::EmitState,
        &PreparedPostClassicTraversal,
        crate::GenerationMetadata,
        Option<footprint::FirstLayerBounds>,
        (f64, f64),
    ),
    (path_conflict, archive_facts, used_filaments, saved_diagnostics): (
        Option<crate::gcode_processor::PathConflict>,
        Option<super::super::ArchivePlate>,
        &[usize],
        Vec<crate::SavedProjectDiagnostic>,
    ),
    context: &mut crate::SlicerContext<'_>,
) -> Result<(), crate::SliceError> {
    result.result.path_conflict = path_conflict;
    result.result.traditional_timelapse_unsupported = state.traditional_timelapse_unsupported;
    archive::attach_result_archive(
        result,
        archive_facts,
        traversal,
        used_filaments,
        context.export_statistics,
    )?;
    let mut saved_diagnostics = saved_diagnostics;
    saved_diagnostics.extend(state.saved_diagnostics.iter().cloned());
    result.saved_diagnostics = saved_diagnostics;
    let source_filename = context
        .source_filename
        .as_deref()
        .or_else(|| context.gcode_filename.map(|(input, _)| input))
        .unwrap_or("");
    let start = file_start::FileStart {
        traversal,
        metadata,
        first_layer_bounds,
        layer_count: state.total_layer_count,
    };
    let total_toolchanges = state.wipe_tower.as_ref().map_or_else(
        || state.initial_filaments.total_toolchanges(),
        wipe_tower::Integration::tool_changes,
    );
    let finished = filename::render(
        &start,
        state,
        filename::RenderInput {
            input_file: None,
            source_filename: Some(source_filename),
            default_extension: true,
            fold: true,
        },
        filename::Statistics::Finished(filename::FinishedStatistics {
            totals: &result.print_statistics,
            normal_time: result.result.print_statistics.normal_time,
            tower: tower_statistics,
            initial_tool: state.initial_filaments.initial(),
            initial_no_support: state.initial_filaments.non_support(),
            total_toolchanges,
        }),
    );
    if let Some((_, name)) = context.gcode_filename {
        name.replace(Some(finished.clone()));
    }
    match finished {
        Ok(name) => {
            result.result.finished_sliced_filename = filename::sliced_name(&name);
            result.result.finished_filename = name;
        }
        Err(error) => result.result.finished_filename_error = Some(error),
    }
    Ok(())
}
