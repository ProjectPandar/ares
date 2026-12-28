use crate::{
    args::{Action, ConflictTiming, DirectSliceArgs},
    failure::{CliFailure, slice_error_to_failure},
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
) -> Result<(), CliFailure> {
    let export_before_slice = args.actions.before_slice(Action::ExportSettings);
    crate::data_dir::ensure(args.datadir.as_deref());
    let selection = guards::selection(args);
    let selected_plate = u32::try_from(selection).unwrap_or(0);
    #[cfg(target_os = "linux")]
    let pipe = crate::progress_pipe::ProgressPipe::start_project(args);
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
    errors::reject_saved_stl_flags(
        (&args.clone_objects, &args.load_filament_ids),
        &mut args.diagnostics,
        &output,
    )?;
    let input = &args.inputs[0];
    crate::slice_order::before_slice(args, &output)?;
    let info_text =
        guards::saved_project_info(preloaded_project.as_ref(), &bytes_arc, input, args, &output)?;
    if args.actions.help_between_info_and_slice() {
        if let Some(text) = &info_text {
            crate::cli_info::print_text(text)?;
        }
        crate::args::print_help();
    }
    let context = context::base(args)
        .with_cli_skip_objects(&args.skip_objects)
        .with_cli_repetitions(args.repetitions.unwrap_or(1));
    if selection == 0 {
        let mut diagnostics = context::take_diagnostics(&mut args.diagnostics);
        let no_check = args.slice_no_check();
        let export_slicedata = args.slice_export_slicedata();
        let slicedata_conflict_after_slice =
            args.slicedata_conflict() == Some(ConflictTiming::AfterSlice);
        let output_name = RefCell::new(None);
        let input_file = input.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let context = with_output(context, (input_file, &output), &output_name);
        slice_plates::run(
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
                orient: args.orient == Some(1),
                repair: args.repair == Some(true),
                allow_newer_file: args.allow_newer_file,
                no_check,
                strict: args.strict_enabled(),
                export_statistics: statistics,
                export_settings: args.export_settings.as_deref(),
                export_before_slice,
                enable_timelapse: args.enable_timelapse,
                export_slicedata,
                load_slicedata: args.slice_load_slicedata(),
                slicedata_conflict_after_slice,
                diagnostics: Some(&mut diagnostics),
                #[cfg(target_os = "linux")]
                report_plate: 1,
                #[cfg(target_os = "linux")]
                pipe,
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
        )?;
        guards::print_deferred_info(args, info_text.as_deref())?;
        return Ok(());
    }
    let map_err = |error| errors::project_load(error, (input, &output), selected_plate);
    let input_filename = input
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let mut project = match preloaded_project {
        Some(project) => project,
        None => CliPresetProject::open_3mf_named(
            bytes_arc.clone(),
            args.allow_newer_file,
            input_filename,
        )
        .map_err(map_err)?,
    };
    // OrcaSlicer.cpp:1758,1999–2002 reports an empty import before preset processing.
    if let Some(loaded) = project.project()
        && let Err(error) = loaded.check_selected_import(selected_plate)
    {
        return Err(CliFailure::empty_selected_import(input, &output, error));
    }
    let orient = args.orient == Some(1);
    project.check_post_process(&context).map_err(map_err)?;
    if args.repair == Some(true) {
        project.repair_volumes().map_err(map_err)?;
    }
    crate::failure::reject_technology_mismatch(&project, &overrides, input, &output)?;
    project
        .apply_uptodate_compatible_printers((args.uptodate, args.load_settings.is_some()))
        .map_err(map_err)?;
    warnings.record(input, &output, project.substitutions());
    // OrcaSlicer.cpp:4904 emits "Loading files finished" before the plate
    // selection is validated at OrcaSlicer.cpp:5291-5299.
    #[cfg(target_os = "linux")]
    pipe.loading_finished();
    let refresh = (
        args.uptodate,
        RefreshInputs {
            datadir: args.datadir.as_deref(),
            resources_dir: None,
            settings: args.uptodate_settings.as_deref(),
            filaments: args.uptodate_filaments.as_deref(),
            #[cfg(target_os = "linux")]
            output: &output,
        },
    );
    let plate = match project.validate_plate_selection(selection) {
        Ok(plate) => plate,
        Err(error) => {
            let upward_report = if let SliceError::InvalidPlateSelection { selection, total } =
                &error
            {
                let presets = presets::load(&mut project, refresh, files, &mut args.diagnostics)?;
                let invalid = ((*selection, *total), args.repetitions.unwrap_or(1) > 1);
                presets.invalid_plate(&mut args.diagnostics, invalid, &output)?
            } else {
                Vec::new()
            };
            return Err(slice_error_to_failure(
                error,
                &output,
                #[cfg(target_os = "linux")]
                0,
            )
            .with_upward_report(upward_report));
        }
    };
    let presets = presets::load(&mut project, refresh, files, &mut args.diagnostics)?;
    repetitions::admit_non_bbl(
        (project.is_bbl_family_3mf(), args.repetitions, selection),
        (&output, &mut args.diagnostics),
    )?;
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
    let targets = presets.downward_targets(&project, (args, &output))?;
    let context = crate::custom_gcodes::load(
        context
            .with_slicedata_load(load)
            .with_downward_check(&targets, &mut downward_machines),
        args.project_actions.load_custom_gcodes.as_deref(),
        &output,
        plate as i32 - 1,
    )?;
    let pending = crate::settings_export::prepare(args, &output, &overrides)?;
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
    #[cfg(target_os = "linux")]
    let mut progress = pipe.begin_selected_project(&project, plate);
    #[cfg(target_os = "linux")]
    let context = crate::progress_pipe::with_callback(context, &mut progress);
    let filename = RefCell::new(None);
    let open = |path: &mut _| {
        let name = filename.borrow();
        open_plate(path, name.as_ref(), &mut diagnostics.borrow_mut())
    };
    let mut sliced_plate = SlicedPlate::default();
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
                (refresh.as_deref(), catalog.as_deref()),
                None,
            );
            diagnostics.borrow_mut().variant_misses(refresh.as_deref());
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
    #[cfg(target_os = "linux")]
    let report_only = matches!(&outcome, Ok(DirectOutcome::ReportOnly));
    if matches!(&outcome, Ok(_) | Err(SliceError::SlicingWarningsRejected)) {
        crate::failure::slicing::check_direct(
            (
                &mut diagnostics.borrow_mut(),
                args.slice_no_check(),
                args.strict_enabled(),
            ),
            #[cfg(target_os = "linux")]
            &output,
            (plate, &sliced_plate),
            &upward_machines,
        )
        .map_err(|failure| failure.with_downward_report(downward_machines.clone()))?;
    }
    let outcome = outcome.map_err(|error| {
        crate::failure::slicing::selected_failure(
            error,
            &output,
            (plate, &sliced_plate),
            (
                &mut diagnostics.borrow_mut(),
                directory,
                args.slice_no_check(),
            ),
            (filename.borrow().as_ref(), files == (None, None)),
        )
        .with_upward_report(upward_machines.clone())
        .with_downward_report(downward_machines.clone())
    })?;
    outcome::finish(
        outcome,
        (directory, statistics, &output, plate, &sliced_plate),
        &mut diagnostics.borrow_mut(),
        |log| prepare_parent(directory, Some(log)),
    )?;
    #[cfg(target_os = "linux")]
    pipe.plate_finished();
    time_limit::check(
        timer,
        &output,
        &mut diagnostics.borrow_mut(),
        plate,
        &sliced_plate,
    )?;
    crate::settings_export::finish(pending)?;
    crate::slice_cache::export(
        args.slice_export_slicedata(),
        plate,
        &output,
        &sliced_plate,
        diagnostics.borrow().debug_level() >= 4,
    )?;
    let mut completed = Vec::new();
    crate::slice_order::after_slice(args, &output, plate, &sliced_plate, &mut completed)?;
    guards::print_deferred_info(args, info_text.as_deref())?;
    #[cfg(target_os = "linux")]
    context::write_success(
        args,
        &output,
        (plate, sliced_plate),
        (&upward_machines, &downward_machines),
        (warnings, report_only),
    );
    #[cfg(target_os = "linux")]
    pipe.finish_project();
    Ok(())
}
