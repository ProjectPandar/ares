mod options;
mod plates;

use std::path::Path;

use ares_core::{
    CliSavedSlicedProject, CliUpwardMachine, ConfigOverrides, LoadSettingsRequest,
    NativeRefreshPresets, SavedSlicedReplacement, SliceError, SlicedPlate, UpwardMachineInput,
};

use crate::{CliFailure, PositionalWarnings, args::DirectSliceArgs};

use super::options::ExportReports;

pub(super) fn export(
    args: &mut DirectSliceArgs,
    (input, filename): (&[u8], &str),
    presets: LoadSettingsRequest<'_>,
    (warnings, version_report): (&mut PositionalWarnings, &Path),
    (reports, overrides, pipe): (
        ExportReports<'_>,
        &ConfigOverrides,
        &super::progress::Progress,
    ),
) -> Result<Result<Vec<u8>, SliceError>, CliFailure> {
    let ExportReports {
        upward: upward_report,
        downward: downward_report,
        completed,
    } = reports;
    let mut project = match CliSavedSlicedProject::admit(input, filename, args.allow_newer_file) {
        Ok(project) => project,
        Err(error) => return Ok(Err(error)),
    };
    let selected = args.selection == Some(1)
        && !args.min_save
        && !args.uptodate
        && presets.settings.is_empty()
        && presets.filaments.is_empty();
    if let Some(plate) = args.selection.filter(|&plate| plate > 0) {
        project
            .check_selected_import(plate as u32)
            .map_err(|error| {
                CliFailure::empty_selected_import(&args.inputs[0], version_report, error)
            })?;
    }
    if args.repair == Some(true)
        && let Err(error) = project.repair_volumes()
    {
        return Ok(Err(error));
    }
    warnings.record(&args.inputs[0], version_report, project.substitutions());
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
    let explicit_bbl =
        replacements && project.is_bbl_family_3mf() && !args.uptodate && source.is_some();
    let refresh = if explicit_bbl {
        let request = crate::settings_export::saved_export(args, version_report, overrides);
        crate::native_refresh::load_for_explicit_saved(&request, source.as_ref(), &presets)?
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
                )
            })
            .transpose()?
    };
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
        source.as_ref(),
        (presets.settings, presets.filaments, loaded_sources.as_ref()),
        (refresh.as_ref(), catalog),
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
    *upward_report = match source.as_ref() {
        Some(source) => match source.select(upward_input()) {
            Ok(report) => report,
            Err(error) => return Ok(Err(error)),
        },
        None => Vec::new(),
    };
    let targets = crate::downward::load_with_upward(
        &args.project_actions,
        version_report,
        (project.saved_printer_identity().as_ref(), None),
        (source.as_ref(), upward_input()),
    )?;
    if let Err(failure) = crate::slice_order::before_slice(args, version_report) {
        return Err(failure
            .with_upward_report(std::mem::take(upward_report))
            .with_downward_report(project.check_downward(selection, &targets)));
    }
    if let Err(error) = project.validate_plate_selection(selection) {
        *downward_report = project.check_downward(selection, &targets);
        if let SliceError::InvalidPlateSelection { selection, total } = &error {
            args.diagnostics.invalid_plate_selection(*selection, *total);
        }
        return Ok(Err(error));
    }
    let pending = crate::settings_export::prepare(args, version_report, overrides)?;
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
    let log_slicedata = |plate, ret| diagnostics.borrow_mut().slicedata_load_fallback(plate, ret);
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
            orient: args.orient == Some(1),
            enable_timelapse: args.enable_timelapse,
            max_triangle_count: args.mtcpp.unwrap_or_default(),
            export_slicedata: export_slicedata.as_deref(),
            load_slicedata: load_slicedata.as_deref(),
        },
        &targets,
        downward_report,
        custom_gcodes,
    )
    .with_cli_slicedata_fallback(&log_slicedata)
    .with_cli_bed_reduction(&log_bed)
    .with_gcode_diagnostic(&log_gcode)
    .with_validation_warning(&mut log_validation_warning);
    #[cfg(target_os = "linux")]
    pipe.loading_finished();
    #[cfg(target_os = "linux")]
    let plate_count = if selection == 0 {
        project.plate_count()
    } else {
        1
    };
    #[cfg(target_os = "linux")]
    pipe.select_saved_plate(selection.max(1) as u32, plate_count);
    #[cfg(target_os = "linux")]
    let mut progress = pipe.prepare_slice();
    #[cfg(target_os = "linux")]
    let context = crate::progress_pipe::with_callback(context, &mut progress);
    #[cfg(not(target_os = "linux"))]
    let _ = pipe;
    if selected && project.has_single_saved_plate() {
        let mut plate = SlicedPlate::default();
        let loose = args.outputdir.as_ref().map(|dir| dir.join("plate_1.gcode"));
        let output_name = std::cell::RefCell::new(None);
        let context = if loose.as_ref().is_some_and(|path| path.is_dir()) {
            context.with_gcode_filename(filename, &output_name)
        } else {
            context
        };
        let cache_failure = std::cell::RefCell::new(None);
        let result = project.export_single_plate_with_gcode(
            filename,
            (catalog, upward),
            (context, &mut plate, overrides),
            |id, bytes, plate| {
                if let Some(path) = &loose {
                    crate::gcode_file_sink::write_loose_gcode(
                        output_name.borrow().as_ref(),
                        path,
                        bytes,
                        (id, plate),
                        &mut diagnostics.borrow_mut(),
                    )?;
                }
                crate::slice_cache::export_plate(
                    (
                        export_slicedata.as_deref(),
                        id,
                        version_report,
                        plate,
                        tab_slicedata,
                    ),
                    &mut cache_failure.borrow_mut(),
                )
            },
        );
        let diagnostics = diagnostics.into_inner();
        if let Some(failure) = cache_failure.into_inner() {
            return Err(failure
                .with_upward_report(std::mem::take(upward_report))
                .with_downward_report(std::mem::take(downward_report)));
        }
        if matches!(result, Ok(_) | Err(SliceError::SlicingWarningsRejected)) {
            crate::failure::slicing::check_direct(
                (diagnostics, no_check, strict_mode),
                #[cfg(target_os = "linux")]
                version_report,
                (1, &plate),
                upward_report,
            )
            .map_err(|failure| failure.with_downward_report(downward_report.clone()))?;
        }
        let error = match result {
            Ok(bytes) => {
                completed.push((1, plate));
                crate::settings_export::finish(pending)?;
                #[cfg(target_os = "linux")]
                pipe.plate_finished();
                return Ok(Ok(bytes));
            }
            Err(error) => error,
        };
        let error = plates::single_plate_error(
            error,
            plate,
            (diagnostics, no_check),
            plates::SinglePlatePaths {
                version_report,
                loose: loose.as_deref(),
                outputdir: args.outputdir.as_deref(),
                output_name: output_name.borrow().as_ref(),
            },
            (
                std::mem::take(upward_report),
                std::mem::take(downward_report),
            ),
        )?;
        return Ok(Err(error));
    }
    let output_name = std::cell::RefCell::new(None);
    let context = context.with_gcode_filename(filename, &output_name);
    let rejected = std::cell::RefCell::new(None);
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
        |id, bytes, plate| {
            let mut diagnostics = diagnostics.borrow_mut();
            if let Err(failure) = crate::failure::slicing::check_direct(
                (&mut diagnostics, no_check, strict_mode),
                #[cfg(target_os = "linux")]
                version_report,
                (id, plate),
                &[],
            ) {
                *rejected.borrow_mut() = Some(failure);
                return Err(SliceError::SlicingWarningsRejected);
            }
            if let Some(directory) = &args.outputdir {
                let path = directory.join(format!("plate_{id}.gcode"));
                let name = output_name.borrow();
                crate::gcode_file_sink::write_loose_gcode(
                    name.as_ref().filter(|_| path.is_dir()),
                    &path,
                    bytes,
                    (id, plate),
                    &mut diagnostics,
                )?;
            }
            crate::slice_cache::export_plate(
                (
                    export_slicedata.as_deref(),
                    id,
                    version_report,
                    plate,
                    tab_slicedata,
                ),
                &mut rejected.borrow_mut(),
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
    match result {
        Ok(bytes) => {
            crate::settings_export::finish(pending)?;
            Ok(Ok(bytes))
        }
        Err(failure) => Err(plates::failure(
            failure,
            rejected.into_inner(),
            (diagnostics, no_check, strict_mode),
            version_report,
            (
                std::mem::take(upward_report),
                std::mem::take(downward_report),
                std::mem::take(completed),
            ),
        )),
    }
}

pub(super) fn auto_arrange_saved(
    args: &DirectSliceArgs,
    stl: bool,
    sliced: bool,
    models: &[(Vec<u8>, &str)],
) -> bool {
    if stl || sliced || args.inputs.len() != 1 {
        return false;
    }
    let Some((input, filename)) = models.first() else {
        return args.arrange.forced();
    };
    if !ares_core::is_saved_project_input(input, filename) {
        return args.arrange.forced();
    }
    let marked = ares_core::saved_project_is_bbl_family(input);
    args.arrange.forced() || (!args.arrange.disabled() && !marked)
}
