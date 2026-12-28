use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slice_error_to_failure, slicedata::SliceOutcome},
    gcode_file_sink::{AtomicFileSink, PlateSink, open_plate, prepare_parent, with_output},
    native_refresh::RefreshInputs,
    preset_sources::{apply_default_filament, take_cli_config_overrides},
    slice_plates::{self, PlateOptions},
};
use ares_core::{
    CliPresetProject, CliProjectSliceRequest, CliUpwardMachine, GenerationMetadata, SliceError,
    SlicedPlate, UpwardMachineInput,
};
use context::DirectOutcome;
use std::cell::RefCell;
mod context;
pub(crate) mod errors;
mod guards;
mod outcome;
mod presets;
mod repetitions;
mod replacement;
mod time_limit;
use presets::ProjectPresets;
pub(super) async fn run(
    args: &mut DirectSliceArgs,
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
    pipe: &crate::progress_pipe::ProgressPipe,
) -> Result<SliceOutcome, CliFailure> {
    let precheck = args.cli_precheck;
    crate::data_dir::ensure(args.datadir.as_deref());
    let selection = if precheck {
        args.selection.unwrap_or(0)
    } else {
        guards::selection(args)
    };
    let selected_plate = u32::try_from(selection).unwrap_or(0);
    let overrides = take_cli_config_overrides(args)?;
    let directory = args.outputdir.as_deref();
    let statistics = args.export_statistics;
    let output = guards::output_path(args, selection);
    apply_default_filament(&mut args.load_filaments, args.load_defaultfila, &output)?;
    let files = (
        args.load_settings.as_deref(),
        args.load_filaments.as_deref(),
    );
    let replacement_refresh_settings = replacement::replacement_refresh_settings(
        args.uptodate,
        args.uptodate_settings.as_deref(),
        files,
    );
    let (bytes_arc, preloaded_project) = guards::read_input(args, &output, admission)?;
    let input = &args.inputs[0];
    let context = context::base(args)
        .with_cli_skip_objects(&args.skip_objects)
        .with_cli_repetitions(args.repetitions.unwrap_or(1));
    if selection == 0 {
        let mut diagnostics = context::take_diagnostics(&mut args.diagnostics);
        let no_check = args.slice_no_check();
        let export_slicedata = args.slice_export_slicedata();
        let output_name = RefCell::new(None);
        let input_file = input.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let context = with_output(context, (input_file, &output), &output_name);
        let result = slice_plates::run(
            PlateOptions {
                input,
                directory,
                actions: &args.project_actions,
                datadir: args.datadir.as_deref(),
                time_limit: args.mstpp.last().copied().unwrap_or_default(),
                load_settings: files.0.map(crate::preset_sources::borrow_preset_labels),
                load_filaments: files.1.map(crate::preset_sources::borrow_preset_labels),
                project_preset_catalog: None,
                resources_dir: None,
                uptodate: args.uptodate && files.0.is_none() && files.1.is_none(),
                uptodate_settings: args.uptodate_settings.as_deref(),
                uptodate_filaments: args.uptodate_filaments.as_deref(),
                replacement_refresh_settings,
                orient: args.effective_orient(),
                repair: args.repair == Some(true),
                allow_newer_file: args.allow_newer_file,
                no_check,
                strict: args.strict_enabled(),
                export_statistics: statistics,
                export_slicedata,
                load_slicedata: args.slice_load_slicedata(),
                diagnostics: Some(&mut diagnostics),
                #[cfg(target_os = "linux")]
                report_plate: 1,
            },
            (selection, bytes_arc.clone(), preloaded_project),
            &overrides,
            (
                context
                    .with_cli_saved_transforms(args.saved_transform.ordered())
                    .with_cli_ensure_on_bed(args.ensure_on_bed == Some(true))
                    .with_cli_arrange_mode(args.arrange.core_mode())
                    .with_cli_load_placement(true)
                    .with_no_check(no_check)
                    .with_cli_path_conflict_check()
                    .with_enable_timelapse(args.enable_timelapse),
                warnings,
                &output_name,
            ),
            pipe,
        );
        args.diagnostics = diagnostics;
        return result;
    }
    let map_err = |error| errors::project_load(error, (input, &output), selected_plate);
    let input_filename = input
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let mut project = match preloaded_project {
        Some(project) => project,
        None => {
            CliPresetProject::open_3mf(bytes_arc.clone(), args.allow_newer_file, input_filename)
                .map_err(map_err)?
        }
    };
    // OrcaSlicer.cpp:1758,1999–2002 reports an empty import before preset processing.
    if let Some(loaded) = project.project()
        && let Err(error) = loaded.check_selected_import(selected_plate)
    {
        return Err(CliFailure::empty_selected_import(input, &output, error));
    }
    let orient = args.effective_orient();
    project.check_post_process(&context).map_err(map_err)?;
    if args.repair == Some(true) {
        project.repair_volumes().map_err(map_err)?;
    }
    crate::failure::reject_technology_mismatch(&project, &overrides, input, &output)?;
    project
        .apply_uptodate_unmarked((
            args.uptodate,
            args.load_settings.is_some(),
            args.load_filaments.is_some(),
        ))
        .map_err(map_err)?;
    warnings.record(input, &output, project.substitutions());
    let make_refresh = || {
        (
            args.uptodate,
            RefreshInputs {
                datadir: args.datadir.as_deref(),
                resources_dir: None,
                settings: args.uptodate_settings.as_deref(),
                filaments: args.uptodate_filaments.as_deref(),
                #[cfg(target_os = "linux")]
                output: &output,
            },
        )
    };
    let presets = presets::load(&mut project, make_refresh(), files, &mut args.diagnostics)?;
    let targets = presets.downward_targets(&project, (args, &output))?;
    let plate = match project.validate_plate_selection(selection) {
        Ok(plate) => plate,
        Err(error) => {
            let (upward_report, downward_report) =
                if let SliceError::InvalidPlateSelection { selection, total } = &error {
                    let downward = project
                        .project()
                        .map_or_else(Vec::new, |p| p.check_downward(*selection, &targets));
                    let upward = presets::admit_invalid_plate(
                        (project, presets),
                        make_refresh(),
                        files,
                        (
                            &mut args.diagnostics,
                            &output,
                            &overrides,
                            replacement_refresh_settings,
                        ),
                        ((*selection, *total), args.repetitions.unwrap_or(1) > 1),
                    )?;
                    (upward, downward)
                } else {
                    (Vec::new(), Vec::new())
                };
            return Err(slice_error_to_failure(
                error,
                &output,
                #[cfg(target_os = "linux")]
                0,
            )
            .with_upward_report(upward_report)
            .with_downward_report(downward_report));
        }
    };
    repetitions::admit_non_bbl(
        (project.is_bbl_family_3mf(), args.repetitions, selection),
        (&output, &mut args.diagnostics),
    )?;
    if !project.is_bbl_family_3mf()
        && selection > 0
        && selection as usize > project.cli_plate_count()
    {
        return Ok(SliceOutcome::new(
            Vec::new(),
            #[cfg(target_os = "linux")]
            warnings.take(),
            Vec::new(),
            Vec::new(),
        ));
    }
    let context = context
        .with_cli_manual_filament_check()
        .with_cli_saved_transforms(args.saved_transform.ordered())
        .with_cli_ensure_on_bed(args.ensure_on_bed == Some(true))
        .with_no_check(args.slice_no_check())
        .with_cli_path_conflict_check()
        .with_enable_timelapse(args.enable_timelapse)
        .with_cli_arrange_mode(args.arrange.core_mode())
        .with_cli_load_placement(true);
    let load = crate::slice_cache::load_payload(args.slice_load_slicedata());
    let mut downward_machines = Vec::new();
    let context = crate::custom_gcodes::load(
        context
            .with_slicedata_load(load)
            .with_downward_check(&targets, &mut downward_machines),
        args.project_actions.load_custom_gcodes.as_deref(),
        &output,
        plate as i32 - 1,
    )?;
    let diagnostics = RefCell::new(context::take_diagnostics(&mut args.diagnostics));
    let mut log_validation_warning = |warning: &ares_core::ValidationWarning| {
        let warning = &warning.message;
        #[cfg(target_os = "linux")]
        pipe.collect_selected_advisory(warning);
        diagnostics
            .borrow_mut()
            .warning(format_args!("got warnings: {warning}"));
    };
    let log_gcode = |event: ares_core::GCodeDiagnostic<'_>| {
        diagnostics.borrow_mut().gcode_diagnostic(directory, event)
    };
    let log_bed = |old, new| diagnostics.borrow_mut().bed_reduction(old, new);
    let log_slicedata = |event| diagnostics.borrow_mut().slicedata_load_fallback(event);
    let context = context
        .with_cli_slicedata_fallback(&log_slicedata)
        .with_cli_bed_reduction(&log_bed)
        .with_gcode_diagnostic(&log_gcode)
        .with_validation_warning(&mut log_validation_warning);
    let mut progress = pipe.begin_selected_project(&project, plate);
    let context = crate::progress_pipe::with_callback(context, &mut progress);
    let filename = RefCell::new(None);
    let open = |path: &mut _| {
        let name = filename.borrow();
        open_plate(path, name.as_ref(), &mut diagnostics.borrow_mut())
    };
    let mut sliced_plate = SlicedPlate::default();
    outcome::fill_report_config(&project, &mut sliced_plate);
    let mut upward_machines = Vec::new();
    let timer = time_limit::start(args.mstpp.last().copied().unwrap_or_default());
    let outcome = match presets {
        ProjectPresets::Replace(settings, filaments) => {
            let processed = replacement::slice(
                (input, project, plate, &output),
                replacement::Options {
                    settings,
                    filaments,
                    diagnostics: &diagnostics,
                    warnings: &mut *warnings,
                    datadir: args.datadir.as_deref(),
                    overrides: &overrides,
                    refresh_settings: replacement_refresh_settings,
                    orient,
                },
                context,
                &mut sliced_plate,
                args.export_statistics,
            )?;
            upward_machines = std::mem::take(&mut sliced_plate.upward_machines);
            processed.map(|processed| match processed {
                Some(processed) => DirectOutcome::Buffered(processed),
                None => DirectOutcome::ReportOnly,
            })
        }
        ProjectPresets::Saved {
            source,
            machine,
            catalog,
            refresh,
        } => {
            diagnostics.borrow_mut().project_vendors(
                source.as_ref(),
                (&[], &[], None),
                (refresh.as_deref(), catalog.as_deref(), args.uptodate),
                None,
            );
            let mut sink = directory.map_or(PlateSink::Discard, |_| {
                PlateSink::File(AtomicFileSink::for_plate(output.clone(), &open))
            });
            let context = if directory.is_some() && output.is_dir() {
                context.with_gcode_filename(input.to_str().unwrap_or_default(), &filename)
            } else {
                context
            };
            let streamed = project.slice_project_to_sink(
                CliProjectSliceRequest {
                    plate: Some(plate),
                    overrides: &overrides,
                    record_moves: args.export_statistics,
                    orient,
                    upward: CliUpwardMachine {
                        source,
                        input: match refresh.as_deref() {
                            Some(refresh) => UpwardMachineInput::RetainedRefresh(refresh),
                            None => UpwardMachineInput::FetchOriginal(machine.as_deref()),
                        },
                        report: &mut upward_machines,
                    },
                    sliced_plate: &mut sliced_plate,
                },
                (
                    GenerationMetadata::default(),
                    (catalog.as_deref(), refresh.as_deref()),
                ),
                context,
                &mut sink,
            );
            if let Some(error) = sink.take_error() {
                Err(crate::gcode_file_sink::export_error(
                    error,
                    plate,
                    &sliced_plate,
                ))
            } else {
                streamed.map(|streamed| DirectOutcome::Streamed(streamed, sink))
            }
        }
    };
    let outcome = match outcome {
        Err(SliceError::CliPrecheckComplete) if precheck => {
            let mut log = diagnostics.borrow_mut();
            std::mem::swap(&mut args.diagnostics, &mut *log);
            return Ok(SliceOutcome::empty());
        }
        other => other,
    };
    #[cfg(target_os = "linux")]
    let report_only = matches!(&outcome, Ok(DirectOutcome::ReportOnly));
    let outcome = outcome::admit(
        outcome,
        (&output, directory, plate, &sliced_plate),
        (
            &mut diagnostics.borrow_mut(),
            args.slice_no_check(),
            args.strict_enabled(),
        ),
        outcome::AdmitReports {
            filename: filename.borrow().as_ref(),
            embedded: files == (None, None),
            upward: &upward_machines,
            downward: &downward_machines,
        },
    )?;
    outcome::finish(
        outcome,
        (directory, statistics, &output, plate, &sliced_plate),
        &mut diagnostics.borrow_mut(),
        |log| prepare_parent(directory, Some(log)),
    )?;
    #[cfg(target_os = "linux")]
    pipe.plate_finished();
    let mut log = diagnostics.borrow_mut();
    time_limit::check(timer, &output, &mut log, plate, &sliced_plate)?;
    drop(log);
    let tab_slicedata = diagnostics.borrow().debug_level() >= 4;
    crate::slice_cache::export(
        args.slice_export_slicedata(),
        plate,
        &output,
        &sliced_plate,
        tab_slicedata,
    )
    .map_err(|failure| {
        failure
            .with_upward_report(upward_machines.clone())
            .with_downward_report(downward_machines.clone())
    })?;
    args.diagnostics = diagnostics.into_inner();
    #[cfg(target_os = "linux")]
    let outcome_warnings = warnings.take();
    #[cfg(target_os = "linux")]
    {
        let success = crate::result_json::Success {
            strict_mode: args.strict_enabled(),
            output: &output,
            plate,
            plate_index: plate,
            sliced_plate: sliced_plate.clone(),
            upward_machines: &upward_machines,
            downward_machines: &downward_machines,
        };
        if report_only {
            success.write_report_only(outcome_warnings.clone());
        } else {
            success.write(outcome_warnings.clone());
        }
    }
    Ok(SliceOutcome::new(
        vec![(plate, sliced_plate)],
        #[cfg(target_os = "linux")]
        outcome_warnings,
        upward_machines,
        downward_machines,
    ))
}
