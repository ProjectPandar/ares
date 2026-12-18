use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slice_error_to_failure},
    gcode_file_sink::{AtomicFileSink, PlateSink, open_plate, prepare_parent, with_output},
    preset_sources::{apply_default_filament, take_cli_config_overrides},
    slice_plates::{self, PlateOptions},
};
use ares_core::{
    CliPresetProject, CliProjectSliceRequest, CliUpwardMachine, GenerationMetadata, ProcessedGCode,
    SliceError, SlicedPlate, SlicerContext, UpwardMachineInput,
};
use std::{cell::RefCell, fs, io, path::Path};
mod errors;
mod guards;
mod presets;
mod replacement;
mod time_limit;
use presets::ProjectPresets;
pub(super) async fn run(
    args: &mut DirectSliceArgs,
    export_before_slice: bool,
    warnings: &mut crate::PositionalWarnings,
) -> Result<(), CliFailure> {
    crate::data_dir::ensure(args.datadir.as_deref());
    let selection = args
        .selection
        .expect("--slice is required without a subcommand");
    let selected_plate = u32::try_from(selection).unwrap_or(0);
    #[cfg(target_os = "linux")]
    let pipe = crate::progress_pipe::ProgressPipe::start_project(args);
    let overrides = take_cli_config_overrides(args)?;
    guards::reject_selection_zero_flags(args, selection)?;
    let directory = args.outputdir.as_deref();
    let output = directory
        .unwrap_or_else(|| Path::new(""))
        .join(format!("plate_{}.gcode", selection.max(1)));
    apply_default_filament(&mut args.load_filaments, args.load_defaultfila, &output)?;
    let files = (
        args.load_settings.as_deref(),
        args.load_filaments.as_deref(),
    );
    let replacement_refresh_settings = args
        .uptodate
        .then(|| {
            args.uptodate_settings
                .as_deref()
                .filter(|list| !list.is_empty())
                .unwrap_or("")
        })
        .filter(|_| {
            [files.0, files.1]
                .into_iter()
                .flatten()
                .flatten()
                .any(|label| !label.is_empty())
        });
    let bytes = match fs::read(&args.inputs[0]) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(CliFailure::missing_input(
                &args.inputs[0],
                #[cfg(target_os = "linux")]
                &output,
            ));
        }
        Err(error) => return Err(error.into()),
    };
    errors::reject_saved_stl_flags(
        (&args.clone_objects, &args.load_filament_ids),
        &mut args.diagnostics,
        &output,
    )?;
    let input = &args.inputs[0];
    let context = args
        .project_actions
        .context(SlicerContext::new(0))
        .with_allow_mix_temp(args.allow_mix_temp)
        .with_max_triangle_count(args.mtcpp.unwrap_or_default())
        .with_cli_arrange_rotations(args.arrange.allow_rotations)
        .with_cli_allow_multicolor_oneplate(args.arrange.allow_multicolor_oneplate)
        .with_cli_skip_objects(&args.skip_objects)
        .with_cli_repetitions(args.repetitions.unwrap_or(1));
    #[cfg(target_os = "linux")]
    let context = context.with_cli_warning_admission(args.strict);
    if selection == 0 {
        let output_name = std::cell::OnceCell::new();
        let input_file = input.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let context = with_output(context, (input_file, &output), &output_name);
        return slice_plates::run(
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
                no_check: args.no_check,
                strict: args.strict,
                export_settings: args.export_settings.as_deref(),
                export_before_slice,
                enable_timelapse: args.enable_timelapse,
                load_slicedata: args.load_slicedata.as_deref(),
                export_slicedata: args.export_slicedata.as_deref(),
                diagnostics: Some(&mut args.diagnostics),
                #[cfg(target_os = "linux")]
                report_plate: 1,
                #[cfg(target_os = "linux")]
                pipe,
            },
            selection,
            &bytes,
            &overrides,
            (
                context
                    .with_cli_saved_transforms(args.saved_transform.ordered())
                    .with_cli_ensure_on_bed(args.ensure_on_bed == Some(true))
                    .with_cli_arrange_mode(args.arrange.core_mode())
                    .with_cli_load_placement(true)
                    .with_no_check(args.no_check)
                    .with_cli_path_conflict_check()
                    .with_enable_timelapse(args.enable_timelapse),
                warnings,
                &output_name,
            ),
        );
    }
    crate::slice_cache::check_load(args.load_slicedata.as_deref())?;
    let map_err = |error| errors::project_load(error, (input, &output), selected_plate);
    let mut project = CliPresetProject::open_3mf(&bytes, args.allow_newer_file).map_err(map_err)?;
    // OrcaSlicer.cpp:1758,1999–2002 reports an empty import before preset processing.
    if files == (None, None)
        && let Some(loaded) = project.project()
        && let Err(error) = loaded.check_selected_import(selected_plate)
    {
        return Err(CliFailure::empty_selected_import(input, &output, error));
    }
    #[cfg(target_os = "linux")]
    pipe.require_saved_project(&project)?;
    let orient = args.orient == Some(1);
    project.check_post_process(&context).map_err(map_err)?;
    if args.repair == Some(true) {
        project.repair_volumes().map_err(map_err)?;
    }
    crate::failure::reject_technology_mismatch(&project, &overrides, input, &output)?;
    warnings.record(input, &output, project.substitutions());
    // OrcaSlicer.cpp:4904 emits "Loading files finished" before the plate
    // selection is validated at OrcaSlicer.cpp:5291-5299.
    #[cfg(target_os = "linux")]
    pipe.loading_finished();
    let plate = match project.validate_plate_selection(selection) {
        Ok(plate) => plate,
        Err(error) => {
            let upward_report =
                if let SliceError::InvalidPlateSelection { selection, total } = &error {
                    let presets = presets::load(
                        &mut project,
                        args,
                        files,
                        #[cfg(target_os = "linux")]
                        &output,
                    )?;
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
    let presets = presets::load(
        &mut project,
        args,
        files,
        #[cfg(target_os = "linux")]
        &output,
    )?;
    let mut downward_machines = Vec::new();
    let targets = presets.downward_targets(&project, (args, &output))?;
    let context = crate::custom_gcodes::load(
        context
            .with_cli_manual_filament_check()
            .with_cli_saved_transforms(args.saved_transform.ordered())
            .with_cli_ensure_on_bed(args.ensure_on_bed == Some(true))
            .with_no_check(args.no_check)
            .with_cli_path_conflict_check()
            .with_enable_timelapse(args.enable_timelapse)
            .with_downward_check(&targets, &mut downward_machines),
        args.project_actions.load_custom_gcodes.as_deref(),
        &output,
        plate as i32 - 1,
    )?;
    let pending = crate::settings_export::prepare(args, &output, &overrides, export_before_slice)?;
    let diagnostics = RefCell::new(std::mem::replace(
        &mut args.diagnostics,
        crate::diagnostics::DiagnosticLog::silent(),
    ));
    let mut log_validation_warning = |warning: &str| {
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
    let context = context
        .with_cli_bed_reduction(&log_bed)
        .with_gcode_diagnostic(&log_gcode)
        .with_validation_warning(&mut log_validation_warning);
    #[cfg(target_os = "linux")]
    let mut progress = pipe.begin_selected_project(&project, plate);
    #[cfg(target_os = "linux")]
    let context = crate::progress_pipe::with_callback(context, &mut progress);
    let prepare = || prepare_parent(directory, Some(&mut diagnostics.borrow_mut()));
    let filename = std::cell::OnceCell::new();
    let open = |path: &mut _| open_plate(path, filename.get(), &mut diagnostics.borrow_mut());
    enum DirectOutcome<'a> {
        Buffered(ProcessedGCode),
        Streamed(ares_core::StreamedGCode, PlateSink<'a>),
        ReportOnly,
    }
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
                    datadir: args.datadir.as_deref(),
                    overrides: &overrides,
                    refresh_settings: replacement_refresh_settings,
                    orient,
                },
                context
                    .with_cli_arrange_mode(args.arrange.core_mode())
                    .with_cli_load_placement(true),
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
                (&[], &[]),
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
                context
                    .with_cli_arrange_mode(args.arrange.core_mode())
                    .with_cli_load_placement(true),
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
            (&mut diagnostics.borrow_mut(), args.no_check, args.strict),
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
            (&mut diagnostics.borrow_mut(), directory, args.no_check),
            (filename.get(), files == (None, None)),
        )
        .with_upward_report(upward_machines.clone())
        .with_downward_report(downward_machines.clone())
    })?;
    match outcome {
        DirectOutcome::Buffered(processed) => {
            if directory.is_some() {
                prepare()?;
                crate::statistics::write(&output, processed, args.export_statistics, plate)?;
            }
        }
        DirectOutcome::Streamed(streamed, sink) => {
            sink.commit()?;
            if directory.is_some() && args.export_statistics {
                crate::statistics::write_sidecar(&output, &streamed.result, plate)?;
            }
        }
        DirectOutcome::ReportOnly => {}
    }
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
        args.export_slicedata.as_deref(),
        plate,
        &output,
        &sliced_plate,
    )?;
    #[cfg(target_os = "linux")]
    {
        let success = crate::result_json::Success {
            strict_mode: args.strict,
            output: &output,
            plate,
            plate_index: plate,
            sliced_plate,
            upward_machines: &upward_machines,
            downward_machines: &downward_machines,
        };
        if report_only {
            success.write_report_only(warnings.take());
        } else {
            success.write(warnings.take());
        }
    }
    #[cfg(target_os = "linux")]
    pipe.finish_project();
    Ok(())
}
