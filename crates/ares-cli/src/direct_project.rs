use std::{cell::RefCell, fs, io, path::Path};

use ares_core::{
    CliPresetProject, CliProjectSliceRequest, CliUpwardMachine, GenerationMetadata, ProcessedGCode,
    SliceError, SlicedPlate, SlicerContext, UpwardMachineInput,
};

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slice_error_to_failure},
    gcode_file_sink::{AtomicFileSink, PlateSink},
    preset_sources::{apply_default_filament, take_cli_config_overrides},
    slice_plates::{self, PlateOptions},
};

mod data_dir;
mod presets;
mod replacement;
mod time_limit;

use presets::ProjectPresets;

pub(super) async fn run(
    mut args: DirectSliceArgs,
    warnings: &mut crate::PositionalWarnings,
) -> Result<(), CliFailure> {
    let datadir = args.datadir.take();
    let datadir = datadir
        .as_deref()
        .filter(|path| !path.as_os_str().is_empty());
    data_dir::ensure(datadir);
    let selection = args
        .selection
        .expect("--slice is required without a subcommand");
    let selected_plate = u32::try_from(selection).unwrap_or(0);
    #[cfg(target_os = "linux")]
    let pipe = crate::progress_pipe::ProgressPipe::start_project(&args);
    let overrides = take_cli_config_overrides(&mut args)?;
    if selection == 0
        && let Some((_, flag)) = [
            (args.strict, "--strict"),
            (args.export_statistics, "--export-statistics"),
        ]
        .into_iter()
        .find(|(present, _)| *present)
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{flag} is not supported with --slice 0 for a saved project"),
        )
        .into());
    }
    let input = &args.inputs[0];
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
    let bytes = match fs::read(input) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(CliFailure::missing_input(
                input,
                #[cfg(target_os = "linux")]
                &output,
            ));
        }
        Err(error) => return Err(error.into()),
    };
    let context = args
        .project_actions
        .context(SlicerContext::new(0))
        .with_cli_arrange_rotations(args.arrange.allow_rotations)
        .with_cli_allow_multicolor_oneplate(args.arrange.allow_multicolor_oneplate);
    #[cfg(target_os = "linux")]
    let context = context.with_cli_warning_admission(args.strict);
    if selection == 0 {
        return slice_plates::run(
            PlateOptions {
                input,
                directory,
                actions: &args.project_actions,
                datadir,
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
                    .with_max_triangle_count(args.mtcpp.unwrap_or_default())
                    .with_cli_saved_transforms(args.saved_transform.ordered())
                    .with_cli_ensure_on_bed(args.ensure_on_bed == Some(true))
                    .with_cli_arrange_mode(args.arrange.core_mode())
                    .with_cli_load_placement(true)
                    .with_no_check(args.no_check)
                    .with_cli_path_conflict_check()
                    .with_enable_timelapse(args.enable_timelapse),
                warnings,
            ),
        );
    }
    let map_err = |error| {
        CliFailure::positional_project_load_error(
            error,
            input,
            &output,
            #[cfg(target_os = "linux")]
            selected_plate,
        )
    };
    let mut project = CliPresetProject::open_3mf(&bytes, args.allow_newer_file).map_err(map_err)?;
    // OrcaSlicer.cpp:1758,1999–2002 reports an empty import before preset processing.
    if files == (None, None)
        && let Some(loaded) = project.project()
        && let Err(error) = loaded.check_selected_import(selected_plate)
    {
        let path = crate::positional_warnings::resolve_input(input);
        return Err(CliFailure::admission_error(
            #[cfg(target_os = "linux")]
            &output,
            format!("{}: {error}\n", path.display()),
            -6,
            #[cfg(target_os = "linux")]
            0,
            "The input model file to the slicer can not be parsed.",
        ));
    }
    #[cfg(target_os = "linux")]
    pipe.require_saved_project(&project)?;
    let orient = args.orient == Some(1);
    project.check_post_process(&context).map_err(map_err)?;
    if args.repair == Some(true) {
        project.repair_volumes().map_err(map_err)?;
    }
    warnings.record(input, &output, project.substitutions());
    // OrcaSlicer.cpp:4904 emits "Loading files finished" before the plate
    // selection is validated at OrcaSlicer.cpp:5291-5299.
    #[cfg(target_os = "linux")]
    pipe.loading_finished();
    let plate = project
        .validate_plate_selection(selection)
        .map_err(|error| {
            slice_error_to_failure(
                error,
                &output,
                #[cfg(target_os = "linux")]
                0,
            )
        })?;
    let presets = presets::load(
        &mut project,
        &args,
        files,
        #[cfg(target_os = "linux")]
        &output,
    )?;
    let mut downward_machines = Vec::new();
    let targets = crate::downward::load(&args.project_actions, &output)?;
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
    let diagnostics = RefCell::new(args.diagnostics);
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
    let context = context
        .with_gcode_diagnostic(&log_gcode)
        .with_validation_warning(&mut log_validation_warning);
    #[cfg(target_os = "linux")]
    let mut progress = pipe.begin_selected_project(&project, plate);
    #[cfg(target_os = "linux")]
    let context = crate::progress_pipe::with_callback(context, &mut progress);
    let prepare_parent =
        || crate::gcode_file_sink::prepare_parent(directory, Some(&mut diagnostics.borrow_mut()));
    enum DirectOutcome<'a> {
        Buffered(ProcessedGCode),
        Streamed(ares_core::StreamedGCode, PlateSink<'a>),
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
                    datadir,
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
            processed.map(DirectOutcome::Buffered)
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
            let mut sink = directory.map_or(PlateSink::Discard, |_| {
                PlateSink::File(AtomicFileSink::new_with_parent(
                    output.clone(),
                    None,
                    &prepare_parent,
                ))
            });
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
            if streamed.is_err()
                && let Some(io_error) = sink.take_error()
            {
                return Err(io_error.into());
            }
            streamed.map(|streamed| DirectOutcome::Streamed(streamed, sink))
        }
    };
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
        let mut diagnostics = diagnostics.borrow_mut();
        if matches!(&error, SliceError::CustomGCode { .. }) {
            diagnostics.template_error(directory, plate);
        }
        if let Some(failure) = crate::failure::slicing::path_conflict(
            &error,
            &mut diagnostics,
            #[cfg(target_os = "linux")]
            &output,
            plate,
            #[cfg(target_os = "linux")]
            &sliced_plate,
        ) {
            return failure
                .with_upward_report(upward_machines.clone())
                .with_downward_report(downward_machines.clone());
        }
        #[cfg(target_os = "linux")]
        let detail = match &error {
            ares_core::SliceError::Validate { message, .. } if args.no_check => {
                Some(message.clone())
            }
            _ => None,
        };
        let failure =
            CliFailure::selected_project_error(error, &output, (plate, files == (None, None)))
                .with_upward_report(upward_machines.clone())
                .with_downward_report(downward_machines.clone());
        #[cfg(target_os = "linux")]
        let failure = failure.with_validation_detail(detail);
        failure
    })?;
    match outcome {
        DirectOutcome::Buffered(processed) => {
            if directory.is_some() {
                prepare_parent()?;
                crate::statistics::write(&output, processed, args.export_statistics, plate)?;
            }
        }
        DirectOutcome::Streamed(streamed, sink) => {
            sink.commit()?;
            if directory.is_some() && args.export_statistics {
                crate::statistics::write_sidecar(&output, &streamed.result, plate)?;
            }
        }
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
    #[cfg(target_os = "linux")]
    crate::result_json::Success {
        strict_mode: args.strict,
        output: &output,
        plate,
        plate_index: plate,
        sliced_plate,
        upward_machines: &upward_machines,
        downward_machines: &downward_machines,
    }
    .write(warnings.take());
    #[cfg(target_os = "linux")]
    pipe.finish_project();
    Ok(())
}
