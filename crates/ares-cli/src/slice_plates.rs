use std::{cell::RefCell, fs, io, path::Path, rc::Rc, sync::Arc};

use ares_core::{
    CliPlateFailureKind, CliPlatesRequest, CliPlatesSettings, CliUpwardMachine, ConfigOverrides,
    GenerationMetadata, SliceError, SlicerContext, UpwardMachineInput,
};

mod admission;
mod downward;
mod files;
mod options;
mod publication;
mod time_limit;
use crate::{
    failure::{CliFailure, slicedata::SliceOutcome},
    native_refresh,
    preset_sources::as_load_settings_files,
};

use files::has_plate_dir;
pub(super) use options::{PlateOptions, output_directory};

pub(super) fn run(
    mut args: PlateOptions<'_>,
    (selection, input, preloaded): (i32, Arc<Vec<u8>>, Option<ares_core::CliPresetProject>),
    overrides: &ConfigOverrides,
    (context, warnings, output_name): (
        SlicerContext<'_>,
        &mut crate::PositionalWarnings,
        &std::cell::RefCell<Option<Result<String, String>>>,
    ),
    pipe: &crate::progress_pipe::ProgressPipe,
) -> Result<SliceOutcome, CliFailure> {
    let cli_precheck = context.cli_precheck_enabled();
    let directory = args.directory;
    let result_path = directory.unwrap_or(Path::new(".")).join("plate_1.gcode");
    let debug_level = args.diagnostics.as_ref().map_or(0, |log| log.debug_level());
    let filename = options::model_filename(args.input)?;
    let loaded_files = args.load_settings.is_some() || args.load_filaments.is_some();
    let mut admitted =
        admission::admit(&args, (input, preloaded), &result_path, overrides, &context)?;
    let context = context.with_cli_manual_filament_check();
    warnings.record(args.input, &result_path, admitted.substitutions());
    let catalog = args
        .project_preset_catalog
        .map(fs::read_to_string)
        .transpose()?;
    let technology = admitted.printer_technology(overrides);
    let (settings_files, filament_files, loaded_sources) =
        args.read(&result_path, technology, Some(warnings))?;
    if let Some(log) = args.diagnostics.as_deref_mut() {
        let resources = crate::installed_resources::resolve(args.resources_dir)?;
        if !args.uptodate {
            crate::compatible_machine::log_missing_original_presets(
                admitted.upward_source().ok().flatten(),
                &resources,
                Some(log),
            );
        }
        if let Some(warning) = admitted.flush_colors_warning(overrides) {
            log.warning(format_args!("{warning}"));
        }
        for _ in 0..admitted.legacy_nozzle_info_warning_count() {
            log.warning(format_args!(
                "load_nozzle_infos_with_compatibility: building nozzle list from filament map and volume types"
            ));
        }
    }
    let settings = as_load_settings_files(&settings_files);
    let filaments = as_load_settings_files(&filament_files);
    let system_catalog;
    let refresh;
    let replacement_refresh;
    let (settings, source, machine_full) = if loaded_files {
        let refresh_settings = args.replacement_refresh_settings.or_else(|| {
            args.uptodate
                .then_some(args.uptodate_settings.unwrap_or_default())
        });
        let uptodate;
        (replacement_refresh, uptodate) = native_refresh::load_for_replacement(
            native_refresh::RefreshInputs {
                datadir: args.datadir,
                resources_dir: args.resources_dir,
                settings: refresh_settings,
                filaments: None,
                #[cfg(target_os = "linux")]
                output: &result_path,
            },
            &mut admitted,
            (
                if catalog.is_none() { &settings } else { &[] },
                &filaments,
                &loaded_sources,
            ),
            args.diagnostics.as_deref_mut(),
        )?;
        (
            CliPlatesSettings::Files {
                settings: &settings,
                filaments: &filaments,
                catalog_json: catalog.as_deref(),
                loaded_sources: Some(&loaded_sources),
                retained_refresh: replacement_refresh.as_ref(),
                uptodate: args.uptodate || uptodate,
            },
            None,
            None,
        )
    } else if let Some(json) = catalog.as_deref() {
        let source = admitted
            .take_upward_source()
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
        (
            CliPlatesSettings::Catalog {
                json,
                uptodate: args.uptodate,
            },
            source,
            None,
        )
    } else {
        let source = admitted
            .take_upward_source()
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
        if args.uptodate
            && let Some(source) = source
        {
            refresh = options::load_retained_refresh(&mut args, &source, &result_path)?;
            (
                CliPlatesSettings::RetainedRefresh(&refresh),
                Some(source),
                None,
            )
        } else {
            let resources = crate::installed_resources::resolve(args.resources_dir)?;
            let machine =
                crate::compatible_machine::read_machine_full(source.as_ref(), &resources)?;
            system_catalog = crate::project_presets::retained_printer_catalog(
                &resources,
                args.datadir,
                source.as_ref(),
                args.resources_dir.is_some(),
            )?;
            (
                CliPlatesSettings::Embedded {
                    system_catalog: system_catalog.as_ref(),
                },
                source,
                machine,
            )
        }
    };
    let upward_input = match &settings {
        CliPlatesSettings::RetainedRefresh(refresh) => UpwardMachineInput::RetainedRefresh(refresh),
        _ if catalog.is_some() => UpwardMachineInput::Embedded,
        _ => UpwardMachineInput::FetchOriginal(machine_full.as_deref()),
    };
    admission::plate_vendors(&mut args, &settings, (source.as_ref(), &admitted));
    let mut upward_report = Vec::new();
    let mut downward_report = Vec::new();
    let context = crate::custom_gcodes::load(
        context,
        args.actions.load_custom_gcodes.as_deref(),
        &result_path,
        selection.saturating_sub(1).max(0),
    )?;
    let (targets, downward_failure) = match downward::load(
        (&args, &result_path, &admitted),
        (&source, upward_input),
        warnings,
    ) {
        Ok(targets) => (targets, None),
        Err(failure) => (Vec::new(), Some(failure)),
    };
    let stop_after_validation = downward_failure.is_some();
    let mut completed = Vec::new();
    let mut timer = crate::direct_stl::time_limit::SliceTimer::start(args.time_limit);
    let (mut publish_failure, mut time_limit_failure) = (None, false);
    let warning_prefix_len = Rc::new(RefCell::new(None));
    let warning_limit = Rc::clone(&warning_prefix_len);
    let diagnostics = RefCell::new(args.diagnostics);
    let log = options::SliceLog {
        diagnostics: &diagnostics,
        pipe,
        directory,
    };
    let mut log_validation_warning = log.validation_warning();
    let (log_bed, log_gcode, log_slicedata) = (
        log.bed_reduction(),
        log.gcode_diagnostic(),
        log.slicedata_fallback(),
    );
    let request = CliPlatesRequest {
        selection,
        filename,
        settings,
        overrides,
        orient: args.orient,
        stop_after_validation,
        upward: CliUpwardMachine {
            source,
            input: upward_input,
            report: &mut upward_report,
        },
    };
    let context = context
        .with_slicedata_load(crate::slice_cache::load_payload(args.load_slicedata))
        .with_downward_check(&targets, &mut downward_report)
        .with_cli_slicedata_fallback(&log_slicedata)
        .with_cli_bed_reduction(&log_bed)
        .with_gcode_diagnostic(&log_gcode)
        .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic)
        .with_orientation_diagnostic(&crate::orientation::print)
        .with_validation_warning(&mut log_validation_warning);
    let mut progress = pipe.prepare_slice();
    let context = crate::progress_pipe::with_callback(context, &mut progress);
    let input_file = args
        .input
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let context = if has_plate_dir(directory) {
        context.with_gcode_filename(input_file, output_name)
    } else {
        context
    };
    let sink_error: Rc<RefCell<Option<io::Error>>> = Rc::new(RefCell::new(None));
    let open_plate = |path: &mut std::path::PathBuf| {
        let mut silent = crate::diagnostics::DiagnosticLog::silent();
        let mut log = diagnostics.borrow_mut();
        let log = log.as_deref_mut().unwrap_or(&mut silent);
        let name = output_name.borrow();
        let filename = name.as_ref().filter(|_| path.is_dir());
        crate::gcode_file_sink::open_plate(path, filename, log)
    };
    let make_sink = |plate, _count, _report: &ares_core::SlicedPlate| {
        output_name.borrow_mut().take();
        pipe.select_saved_plate(plate, _count);
        Ok(match directory {
            Some(directory) => crate::gcode_file_sink::PlateSink::File(
                crate::gcode_file_sink::AtomicFileSink::for_plate(
                    directory.join(format!("plate_{plate}.gcode")),
                    &open_plate,
                )
                .with_error_slot(Rc::clone(&sink_error)),
            ),
            None => crate::gcode_file_sink::PlateSink::Discard,
        })
    };
    let on_complete = |plate,
                       sink: crate::gcode_file_sink::PlateSink,
                       report: &ares_core::SlicedPlate,
                       result: &ares_core::GCodeProcessorResult| {
        let warning_failure = diagnostics.borrow_mut().as_deref_mut().map_or_else(
            || {
                crate::failure::slicing::critical_failure(
                    #[cfg(target_os = "linux")]
                    &result_path,
                    plate,
                    report,
                )
                .map(|(failure, index)| {
                    *warning_limit.borrow_mut() = Some(index);
                    failure
                })
            },
            |diagnostics| {
                let error = crate::failure::slicing::check_direct(
                    (diagnostics, args.no_check, args.strict),
                    #[cfg(target_os = "linux")]
                    &result_path,
                    (plate, report),
                    &[],
                )
                .err();
                if error.is_some() {
                    *warning_limit.borrow_mut() = Some(0);
                }
                error
            },
        );
        if let Some(failure) = warning_failure {
            publish_failure = Some(failure);
            return Err(SliceError::InvalidInput(
                "plate failed slicing admission".to_owned(),
            ));
        }
        if let Err(error) = sink.commit() {
            publish_failure = Some(CliFailure::slice_export_error(
                #[cfg(target_os = "linux")]
                &result_path,
                #[cfg(target_os = "linux")]
                plate,
                error,
            ));
            return Err(SliceError::InvalidInput("cannot export G-code".to_owned()));
        }
        crate::statistics::write_batch_plate(
            (directory, args.export_statistics, plate, result, report),
            &mut publish_failure,
        )?;
        let root = args.export_slicedata;
        let call = (root, plate, &*result_path, report, debug_level >= 4);
        crate::slice_cache::export_plate(call, &mut publish_failure)?;
        pipe.plate_finished();
        completed.push((plate, report.clone()));
        time_limit::publish(time_limit::PublishState {
            timer: &mut timer,
            limit: args.time_limit,
            output: &result_path,
            diagnostics: &diagnostics,
            completed: &mut completed,
            time_limit_failure: &mut time_limit_failure,
            publish_failure: &mut publish_failure,
        })?;
        Ok(())
    };
    let result = admitted.slice_plates_to_sink_with_count_recorded(
        (request, args.export_statistics),
        GenerationMetadata::default(),
        context,
        (make_sink, on_complete),
    );
    if let Err(mut error) = result {
        if cli_precheck
            && matches!(
                &error.kind,
                CliPlateFailureKind::Slice(reason) if matches!(**reason, SliceError::CliPrecheckComplete)
            )
        {
            return Ok(SliceOutcome::empty());
        }
        let diagnostics = diagnostics.borrow_mut().take();
        if publish_failure.is_none()
            && let Some(io_error) = sink_error.borrow_mut().take()
        {
            error.kind = CliPlateFailureKind::Slice(Box::new(
                crate::gcode_file_sink::export_error(io_error, error.plate, &error.report),
            ));
        }
        let mut silent = crate::diagnostics::DiagnosticLog::silent();
        let diagnostics = diagnostics.unwrap_or(&mut silent);
        let failure = match (publish_failure, error.kind) {
            (Some(failure), _) => {
                // Direct admission already attached its consumed warnings to the failure.
                if let Some(limit) = *warning_prefix_len.borrow() {
                    error.report.warnings.truncate(limit);
                }
                #[cfg(target_os = "linux")]
                let failure = if time_limit_failure {
                    failure
                } else {
                    failure.with_plate_batch(error.plate, *error.report, completed)
                };
                failure
            }
            (None, CliPlateFailureKind::Selection) => CliFailure::invalid_slice_selection(
                #[cfg(target_os = "linux")]
                &result_path,
            ),
            (None, CliPlateFailureKind::Slice(reason))
                if matches!(
                    *reason,
                    SliceError::RepetitionsOfAllPlates
                        | SliceError::RepetitionsPlateOutOfRange { .. }
                ) =>
            {
                diagnostics.error(format_args!("{reason}"));
                CliFailure::invalid_parameters(
                    #[cfg(target_os = "linux")]
                    &result_path,
                    String::new(),
                )
            }
            (None, CliPlateFailureKind::Slice(reason))
                if matches!(*reason, SliceError::CliValidationComplete) =>
            {
                downward_failure.unwrap_or_else(|| {
                    crate::failure::plate::plate_failure(
                        *reason,
                        &result_path,
                        (error.plate, *error.report, completed),
                        (diagnostics, directory, output_name.borrow().as_ref()),
                        (args.no_check, args.strict),
                    )
                })
            }
            (None, CliPlateFailureKind::Slice(reason)) => crate::failure::plate::plate_failure(
                *reason,
                &result_path,
                (error.plate, *error.report, completed),
                (diagnostics, directory, output_name.borrow().as_ref()),
                (args.no_check, args.strict),
            ),
        };
        return Err(failure
            .with_upward_report(upward_report)
            .with_downward_report(downward_report));
    }
    if cli_precheck {
        return Ok(SliceOutcome::empty());
    }
    Ok(publication::finish(
        (args.strict, selection),
        &result_path,
        warnings,
        (&upward_report, &downward_report, completed),
    ))
}
