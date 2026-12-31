mod options;

pub(super) use options::auto_arrange_saved;

use std::path::Path;

use ares_core::{
    CliPlateFailure, CliPlateFailureKind, CliSavedSlicedProject, CliUpwardMachine, ConfigOverrides,
    LoadSettingsRequest, NativeRefreshPresets, SavedSlicedReplacement, SliceError,
    UpwardMachineInput,
};

use crate::{CliFailure, args::DirectSliceArgs, direct_stl::repetitions};

use super::options::ExportReports;

pub(super) fn export(
    args: &mut DirectSliceArgs,
    (input, filename): (&[u8], &str),
    presets: LoadSettingsRequest<'_>,
    version_report: &Path,
    (reports, overrides, pipe): (
        ExportReports<'_>,
        &ConfigOverrides,
        &crate::progress_pipe::ProgressPipe,
    ),
) -> Result<Result<Vec<u8>, SliceError>, CliFailure> {
    let ExportReports {
        upward: upward_report,
        downward: downward_report,
        completed,
        warnings,
    } = reports;
    let mut project = match CliSavedSlicedProject::admit(input, filename, args.allow_newer_file) {
        Ok(project) => project,
        Err(error) => return Ok(Err(error)),
    };
    if let Some(plate) = args.selection.filter(|&plate| plate > 0) {
        project
            .check_selected_import(plate as u32)
            .map_err(|error| {
                CliFailure::empty_selected_import(&args.inputs[0], version_report, error)
            })?;
    }
    let source = match project.take_upward_source() {
        Ok(source) => source,
        Err(error) => return Ok(Err(error)),
    };
    let replacements = !presets.settings.is_empty() || !presets.filaments.is_empty();
    let loaded_sources = replacements
        .then(|| {
            crate::preset_sources::sources_for_slice(
                args.datadir.as_deref(),
                (presets.settings, presets.filaments),
                Some(&mut args.diagnostics),
                version_report,
                #[cfg(target_os = "linux")]
                1,
            )
        })
        .transpose()?;
    let resources = crate::installed_resources::resolve(None)?;
    let bbl_last = args.inputs.len() == 1;
    let explicit_bbl = bbl_last
        && replacements
        && project.is_bbl_family_3mf()
        && !args.uptodate
        && source.is_some();
    let mut refresh_log = std::mem::replace(
        &mut args.diagnostics,
        crate::diagnostics::DiagnosticLog::silent(),
    );
    let loaded = if explicit_bbl {
        let request = crate::settings_export::saved_export(args, version_report, overrides);
        crate::native_refresh::load_for_explicit_saved(
            &request,
            source.as_ref(),
            &presets,
            Some(&mut refresh_log),
        )
    } else {
        source
            .as_ref()
            .filter(|_| args.uptodate)
            .map(|source| {
                crate::native_refresh::load_for_project(
                    crate::native_refresh::RefreshInputs {
                        datadir: args.datadir.as_deref(),
                        resources_dir: Some(&resources),
                        settings: args.uptodate_settings.as_deref(),
                        filaments: args.uptodate_filaments.as_deref(),
                        #[cfg(target_os = "linux")]
                        output: version_report,
                    },
                    source,
                    Some(&mut refresh_log),
                )
            })
            .transpose()
    };
    args.diagnostics = refresh_log;
    let refresh = loaded?;
    let catalog_source = source.as_ref().filter(|_| refresh.is_none());
    let original = crate::compatible_machine::read_machine_full(catalog_source, &resources)?;
    let mut catalog = crate::project_presets::sliced_export_catalog(
        &resources,
        args.datadir.as_deref(),
        catalog_source,
    )?;
    // Without --uptodate, retained replacement kinds use the catalog and the saved dirty columns.
    let catalog_refresh =
        (replacements && catalog_source.is_some()).then(|| NativeRefreshPresets {
            system_catalog: catalog.take(),
            ..Default::default()
        });
    let catalog = catalog
        .as_ref()
        .or_else(|| catalog_refresh.as_ref()?.system_catalog.as_ref());
    args.diagnostics.project_vendors(
        source.as_ref().filter(|_| bbl_last),
        (presets.settings, presets.filaments, loaded_sources.as_ref()),
        (refresh.as_ref(), catalog, args.uptodate),
        Some(&resources),
    );
    let upward_input = || {
        refresh.as_ref().map_or(
            UpwardMachineInput::FetchOriginal(original.as_deref()),
            UpwardMachineInput::RetainedRefresh,
        )
    };
    let selection = args.selection.unwrap();
    let custom_gcodes =
        options::load_custom_gcodes(args, version_report, project.is_bbl_family_3mf(), selection)?;
    let targets = crate::downward::load_with_upward(
        &args.project_actions,
        version_report,
        (project.saved_printer_identity().as_ref(), None),
        (source.as_ref(), upward_input()),
        warnings,
    )?;
    // OrcaSlicer.cpp:3005 fills the upward list before `:4938,5291` refuse these two.
    let upward_machines = || {
        source
            .as_ref()
            .map_or_else(|| Ok(Vec::new()), |source| source.select(upward_input()))
    };
    if selection == 0
        && let Err(failure) = repetitions::admit(args, version_report)
    {
        return match upward_machines() {
            Ok(upward) => Err(failure.with_upward_report(upward)),
            Err(error) => Ok(Err(error)),
        };
    }
    if let Err(error) = project.validate_plate_selection(selection) {
        *upward_report = match upward_machines() {
            Ok(upward) => upward,
            Err(error) => return Ok(Err(error)),
        };
        *downward_report = project.check_downward(selection, &targets);
        if let SliceError::InvalidPlateSelection { selection, total } = &error {
            if repetitions::active(args.repetitions) && *selection > 0 {
                args.diagnostics
                    .repetitions_invalid_plate(*selection, *total);
            } else {
                args.diagnostics.invalid_plate_selection(*selection, *total);
            }
        }
        return Ok(Err(error));
    }
    let metadata = args.model_metadata();
    let upward = CliUpwardMachine {
        source,
        input: upward_input(),
        report: upward_report,
    };
    let strict_mode = args.strict_enabled();
    let no_check = args.slice_no_check();
    let export_slicedata = args.slice_export_slicedata().map(Path::to_path_buf);
    let load_slicedata = args.slice_load_slicedata().map(Path::to_path_buf);
    let tab_slicedata = args.diagnostics.debug_level() >= 4;
    let diagnostics = std::cell::RefCell::new(&mut args.diagnostics);
    let log_gcode = |event: ares_core::GCodeDiagnostic<'_>| {
        diagnostics.borrow_mut().gcode_diagnostic(None, event)
    };
    let log_bed = |old, new| diagnostics.borrow_mut().bed_reduction(old, new);
    let log_slicedata = |event| diagnostics.borrow_mut().slicedata_load_fallback(event);
    let load_slicedata_active = load_slicedata.is_some();
    let log_saved = |event| {
        if matches!(event, ares_core::SavedProjectDiagnostic::LoadGroupDone) {
            diagnostics
                .borrow_mut()
                .saved_project_load_done(load_slicedata_active);
        } else {
            diagnostics.borrow_mut().saved_project_diagnostic(event);
        }
    };
    let mut log_validation_warning = |warning: &ares_core::ValidationWarning| {
        let warning = &warning.message;
        #[cfg(target_os = "linux")]
        pipe.collect_selected_advisory(warning);
        diagnostics
            .borrow_mut()
            .warning(format_args!("got warnings: {warning}"));
    };
    let context = options::apply_slice_options(
        options::SavedContextOptions {
            actions: &args.project_actions,
            arrange: &args.arrange,
            transforms: args.saved_transform.ordered(),
            metadata: &metadata,
            no_check,
            strict: strict_mode,
            allow_mix_temp: args.allow_mix_temp,
            orient: args.orient == Some(1),
            skip_objects: &args.skip_objects,
            repetitions: args.repetitions.unwrap_or(1),
            ensure_on_bed: args.ensure_on_bed == Some(true),
            enable_timelapse: args.enable_timelapse,
            max_triangle_count: args.mtcpp.unwrap_or_default(),
            export_slicedata: export_slicedata.as_deref(),
            load_slicedata: load_slicedata.as_deref(),
            export_statistics: args.export_statistics,
        },
        &targets,
        downward_report,
        custom_gcodes,
    )
    .with_cli_slicedata_fallback(&log_slicedata)
    .with_cli_bed_reduction(&log_bed)
    .with_saved_project_diagnostic(&log_saved)
    .with_gcode_diagnostic(&log_gcode)
    .with_validation_warning(&mut log_validation_warning)
    .with_orientation_diagnostic(&crate::orientation::print);
    #[cfg(target_os = "linux")]
    let plate_count = if selection == 0 {
        project.plate_count()
    } else {
        1
    };
    #[cfg(target_os = "linux")]
    if selection > 0 {
        pipe.select_saved_plate(selection as u32, 1);
    } else {
        pipe.select_saved_plate(1, plate_count);
    }
    let mut progress = pipe.prepare_slice();
    let context = crate::progress_pipe::with_callback(context, &mut progress);
    let output_name = std::cell::RefCell::new(None);
    let cache_failure = std::cell::RefCell::new(None);
    let context = context.with_gcode_filename(filename, &output_name);
    let result = project.export_with_report(
        (filename, args.min_save),
        (
            catalog,
            refresh.as_ref().or(catalog_refresh.as_ref()),
            replacements.then_some(SavedSlicedReplacement {
                presets: LoadSettingsRequest {
                    loaded_sources: loaded_sources.as_ref(),
                    ..presets
                },
                uptodate: args.uptodate,
            }),
            upward,
        ),
        (selection, context, completed, overrides),
        |id, bytes, statistics, plate| {
            super::archive::publish_plate(
                (
                    args.outputdir.as_deref(),
                    output_name.borrow().as_ref(),
                    &mut diagnostics.borrow_mut(),
                ),
                (id, bytes, plate),
                (no_check, strict_mode),
            )?;
            crate::statistics::write_batch_plate_bytes(
                (args.outputdir.as_deref(), id, statistics, plate),
                &mut cache_failure.borrow_mut(),
            )?;
            crate::slice_cache::export_plate(
                (
                    export_slicedata.as_deref(),
                    id,
                    version_report,
                    plate,
                    tab_slicedata,
                ),
                &mut cache_failure.borrow_mut(),
                &mut diagnostics.borrow_mut(),
            )?;
            #[cfg(target_os = "linux")]
            {
                pipe.plate_finished();
                if (id as usize) < plate_count {
                    pipe.select_saved_plate(id + 1, plate_count);
                }
            }
            Ok(())
        },
    );
    let diagnostics = diagnostics.into_inner();
    if let Some(failure) = cache_failure.into_inner() {
        return Err(failure
            .with_upward_report(std::mem::take(upward_report))
            .with_downward_report(std::mem::take(downward_report)));
    }
    let CliPlateFailure {
        kind,
        plate,
        report,
    } = match result {
        Ok(bytes) => return Ok(Ok(bytes)),
        Err(failure) => failure,
    };
    let CliPlateFailureKind::Slice(error) = kind else {
        return Err(CliFailure::invalid_slice_selection(
            #[cfg(target_os = "linux")]
            version_report,
        ));
    };
    if matches!(
        *error,
        SliceError::InvalidInput(_) | SliceError::UnsupportedProjectFeature(_)
    ) {
        return Ok(Err(*error));
    }
    // OrcaSlicer.cpp:2988,3000-3005: printer/process compatibility exits
    // before `sliced_info.upward_machines` is populated at `:3005`.
    let before_upward = matches!(
        *error,
        SliceError::ProcessNotCompatible
            | SliceError::NewMachineNotSupported { .. }
            | SliceError::InvalidPrinterTechnology
    );
    let failure = crate::failure::plate::plate_failure(
        *error,
        version_report,
        (plate, *report, std::mem::take(completed)),
        (
            diagnostics,
            args.outputdir.as_deref(),
            output_name.borrow().as_ref(),
        ),
        (no_check, strict_mode),
    );
    if before_upward {
        return Err(failure);
    }
    Err(failure
        .with_upward_report(std::mem::take(upward_report))
        .with_downward_report(std::mem::take(downward_report)))
}
