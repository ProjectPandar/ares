use std::{cell::RefCell, fs, io, path::Path, rc::Rc, sync::Arc};

use ares_core::{
    CliPlateFailureKind, CliPlatesRequest, CliPlatesSettings, CliUpwardMachine, ConfigOverrides,
    GenerationMetadata, SliceError, SlicerContext, UpwardMachineInput,
};

mod admission;
mod downward;
mod options;
mod time_limit;

use crate::{
    failure::CliFailure,
    native_refresh,
    preset_sources::{as_load_settings_files, sources_for_slice},
};

pub(super) use options::{PlateOptions, output_directory};

pub(super) fn run(
    mut args: PlateOptions<'_>,
    (selection, input, preloaded): (i32, Arc<Vec<u8>>, Option<ares_core::CliPresetProject>),
    overrides: &ConfigOverrides,
    (context, warnings, output_name): (
        SlicerContext<'_>,
        &mut crate::PositionalWarnings,
        &std::cell::OnceCell<Result<String, String>>,
    ),
) -> Result<(), CliFailure> {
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
    let (settings_files, filament_files) = args.read_setting_files(&result_path, technology)?;
    #[cfg(target_os = "linux")]
    let pipe = std::mem::take(&mut args.pipe);
    let settings = as_load_settings_files(&settings_files);
    let filaments = as_load_settings_files(&filament_files);
    let loaded_sources;
    let system_catalog;
    let refresh;
    let replacement_refresh;
    let (settings, source, machine_full) = if loaded_files {
        loaded_sources = sources_for_slice(
            args.datadir,
            (&settings, &filaments),
            args.diagnostics.as_deref_mut(),
            &result_path,
            #[cfg(target_os = "linux")]
            args.report_plate,
        )?;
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
            refresh = native_refresh::load_for_project(
                native_refresh::RefreshInputs {
                    datadir: args.datadir,
                    resources_dir: args.resources_dir,
                    settings: args.uptodate_settings,
                    filaments: args.uptodate_filaments,
                    #[cfg(target_os = "linux")]
                    output: &result_path,
                },
                &source,
            )?;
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
    admission::plate_vendors(
        (&mut args, &settings, context.cli_repetitions()),
        (source.as_ref(), &admitted, &result_path),
    )?;
    let upward_input = match &settings {
        CliPlatesSettings::RetainedRefresh(refresh) => UpwardMachineInput::RetainedRefresh(refresh),
        _ if catalog.is_some() => UpwardMachineInput::Embedded,
        _ => UpwardMachineInput::FetchOriginal(machine_full.as_deref()),
    };
    let mut upward_report = Vec::new();
    let mut downward_report = Vec::new();
    let context = crate::custom_gcodes::load(
        context,
        args.actions.load_custom_gcodes.as_deref(),
        &result_path,
        selection.saturating_sub(1).max(0),
    )?;
    let targets = downward::load((&args, &result_path, &admitted), (&source, upward_input))?;
    let pending_export = crate::settings_export::prepare_plates(&args, &result_path, overrides)?;
    let mut completed = Vec::new();
    let mut timer = crate::direct_stl::time_limit::SliceTimer::start(args.time_limit);
    let mut publish_failure = None;
    let mut time_limit_failure = false;
    let mut warning_prefix_len = 0;
    let diagnostics = RefCell::new(args.diagnostics);
    let log = options::SliceLog {
        diagnostics: &diagnostics,
        #[cfg(target_os = "linux")]
        pipe: &pipe,
        directory,
    };
    let mut log_validation_warning = log.validation_warning();
    let log_bed = log.bed_reduction();
    let log_gcode = log.gcode_diagnostic();
    let request = CliPlatesRequest {
        selection,
        filename,
        settings,
        overrides,
        orient: args.orient,
        upward: CliUpwardMachine {
            source,
            input: upward_input,
            report: &mut upward_report,
        },
    };
    let context = context
        .with_downward_check(&targets, &mut downward_report)
        .with_cli_bed_reduction(&log_bed)
        .with_gcode_diagnostic(&log_gcode)
        .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic)
        .with_validation_warning(&mut log_validation_warning);
    #[cfg(target_os = "linux")]
    pipe.loading_finished();
    #[cfg(target_os = "linux")]
    let mut progress = pipe.prepare_slice();
    #[cfg(target_os = "linux")]
    let context = crate::progress_pipe::with_callback(context, &mut progress);
    let sink_error: Rc<RefCell<Option<io::Error>>> = Rc::new(RefCell::new(None));
    let prepare_parent = || options::prepare_parent(directory, &diagnostics);
    let make_sink = |plate, _count, _report: &ares_core::SlicedPlate| {
        #[cfg(target_os = "linux")]
        pipe.select_saved_plate(plate, _count);
        Ok(match directory {
            Some(directory) => crate::gcode_file_sink::PlateSink::File(
                crate::gcode_file_sink::AtomicFileSink::new_with_parent(
                    directory.join(format!("plate_{plate}.gcode")),
                    Some(Rc::clone(&sink_error)),
                    &prepare_parent,
                ),
            ),
            None => crate::gcode_file_sink::PlateSink::Discard,
        })
    };
    let mut printed_orientation = false;
    let on_complete = |plate,
                       sink: crate::gcode_file_sink::PlateSink,
                       report: &ares_core::SlicedPlate,
                       result: &ares_core::GCodeProcessorResult| {
        if !printed_orientation {
            crate::orientation::print(&report.orientation_reports);
            printed_orientation = true;
        }
        let warning_failure = diagnostics.borrow_mut().as_deref_mut().map_or_else(
            || {
                crate::failure::slicing::critical_failure(
                    #[cfg(target_os = "linux")]
                    &result_path,
                    plate,
                    report,
                )
                .map(|(failure, index)| {
                    warning_prefix_len = index;
                    failure
                })
            },
            |diagnostics| {
                crate::failure::slicing::check_direct(
                    (diagnostics, args.no_check, args.strict),
                    #[cfg(target_os = "linux")]
                    &result_path,
                    (plate, report),
                    &[],
                )
                .err()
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
        #[cfg(target_os = "linux")]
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
        if !printed_orientation {
            crate::orientation::print(&error.report.orientation_reports);
        }
        let diagnostics = diagnostics.borrow_mut().take();
        if publish_failure.is_none()
            && let Some(io_error) = sink_error.borrow_mut().take()
        {
            publish_failure = Some(CliFailure::slice_export_error(
                #[cfg(target_os = "linux")]
                &result_path,
                #[cfg(target_os = "linux")]
                error.plate,
                io_error,
            ));
        }
        let mut diagnostics = diagnostics;
        #[cfg(target_os = "linux")]
        if let CliPlateFailureKind::Slice(reason) = &error.kind
            && matches!(reason.as_ref(), SliceError::SlicingWarningsRejected)
            && let Some(diagnostics) = diagnostics.as_deref_mut()
        {
            publish_failure = crate::failure::slicing::check_direct(
                (diagnostics, args.no_check, args.strict),
                &result_path,
                (error.plate, &error.report),
                &[],
            )
            .err();
        }
        #[cfg(target_os = "linux")]
        let conflict_failure = match &error.kind {
            CliPlateFailureKind::Slice(reason) => diagnostics.as_mut().and_then(|diagnostics| {
                crate::failure::slicing::path_conflict(
                    reason,
                    diagnostics,
                    &result_path,
                    error.plate,
                    &error.report,
                )
            }),
            CliPlateFailureKind::Selection => None,
        };
        #[cfg(not(target_os = "linux"))]
        let conflict_failure = None;
        let reported_failure = conflict_failure.is_some() || publish_failure.is_some();
        let failure = conflict_failure
            .or(publish_failure)
            .unwrap_or_else(|| match error.kind {
                CliPlateFailureKind::Selection => CliFailure::invalid_slice_selection(
                    #[cfg(target_os = "linux")]
                    &result_path,
                ),
                CliPlateFailureKind::Slice(mut reason) => {
                    let plate = error.plate;
                    if matches!(reason.as_ref(), SliceError::EmptyFirstLayers { .. }) {
                        // OrcaSlicer.cpp:7114,7141–7156: process threw before this plate's warnings were recorded.
                        error.report.warnings.clear();
                    }
                    if directory.is_some_and(|dir| !dir.as_os_str().is_empty())
                        && let SliceError::ToolpathOutsidePrintableArea { .. } = reason.as_ref()
                        && let Some(write_error) = crate::failure::slicing::stage_retained_gcode(
                            &reason,
                            output_name.get(),
                            &result_path,
                            diagnostics.as_deref_mut(),
                        )
                    {
                        *reason = write_error;
                    }
                    if let Some(diagnostics) = diagnostics {
                        diagnostics.project_slice_error(directory, plate, &reason);
                    }
                    crate::failure::slicing::all_plates_failure(
                        *reason,
                        &result_path,
                        #[cfg(target_os = "linux")]
                        plate,
                        args.no_check,
                    )
                }
            })
            .with_upward_report(upward_report)
            .with_downward_report(downward_report);
        if reported_failure {
            // Direct admission already attached its consumed warnings to the failure.
            error.report.warnings.truncate(warning_prefix_len);
        }
        #[cfg(target_os = "linux")]
        let failure = if time_limit_failure {
            failure
        } else {
            failure.with_plate_batch(error.plate, *error.report, completed)
        };
        return Err(failure);
    }
    crate::settings_export::finish(pending_export)?;
    #[cfg(target_os = "linux")]
    pipe.finish_project();
    #[cfg(target_os = "linux")]
    crate::result_json::write_plate_batch(
        &result_path,
        (selection as u32, args.strict),
        warnings.take(),
        (&upward_report, &downward_report),
        &completed,
    );
    Ok(())
}
