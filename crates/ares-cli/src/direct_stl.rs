use std::{io, path::Path};

use ares_core::{
    GenerationMetadata, LoadSettingsRequest, LoadSettingsSliceRequest, SliceError, SlicedPlate,
    SlicedStlPlate,
};

use crate::slice_order::{after_slice, before_slice};
use crate::{
    args::{Action, DirectSliceArgs},
    failure::{CliFailure, slice_error_to_failure},
    preset_sources::as_load_settings_files,
    settings_export,
};

pub(crate) mod arrange;
pub(crate) mod clone_objects;
mod context;
pub(crate) mod export_settings;
pub(crate) mod filament_ids;
pub(crate) mod ground;
mod info;
mod inputs;
use filament_ids::FilamentIds;
use info::info_text;
pub(crate) mod orient;
mod plates;
pub(crate) mod repetitions;
pub(crate) mod skip_objects;
pub(crate) mod time_limit;
pub(crate) use ground::DirectGroundArgs;

pub(super) async fn run(
    args: &mut DirectSliceArgs,
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    let export_before_slice = args.actions.before_slice(Action::ExportSettings);
    let info_before_slice = args.actions.before_slice(Action::Info);
    let dir = args.outputdir.as_deref().unwrap_or_else(|| Path::new(""));
    let output = dir.join("plate_1.gcode");
    #[cfg(target_os = "linux")]
    let pipe = crate::progress_pipe::ProgressPipe::start_direct(args);
    let saved_slice = args.saved_project_slice();
    let strict_mode = args.strict_enabled();
    if !saved_slice {
        ground::check_early_ground(args, &output)?;
    }
    args.reject_strict_no_check(&output)?;
    if export_settings::early_route(args, &output, warnings, admission)? {
        return Ok(());
    }
    args.diagnostics.startup_version();
    let filament_ids = FilamentIds::current(args);
    if args.export_settings.is_some() && !export_settings::admit_export_input(args) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "--export-settings requires a saved 3MF project or STL input",
        )
        .into());
    }
    if args.inputs.len() == 1 && args.inputs[0].extension().is_some_and(|ext| ext == "3mf") {
        if saved_slice && let Some(message) = args.saved_transform.take_ground_error() {
            args.diagnostics.error(format_args!("{message}"));
            return Err(CliFailure::invalid_parameters(
                #[cfg(target_os = "linux")]
                &output,
                String::new(),
            ));
        }
        return crate::direct_project::run(args, warnings, admission).await;
    }
    let selection = match inputs::slice_selection(args, admission.project(), &output) {
        Ok(selection) => selection,
        Err((failure, selection)) => {
            if let Some(selection) = selection {
                args.diagnostics.invalid_plate_selection(selection, 1);
            }
            return Err(failure);
        }
    };
    let multiple = args.inputs.len() > 1;
    let has_loaded_presets = args.load_settings.is_some() || args.load_filaments.is_some();
    // OrcaSlicer.cpp:5084–5152,5268–5286,5343–5357: transform, orient, then arrange.
    let single_loaded_stl_slice = has_loaded_presets && inputs::selects_single_stl(args);
    let plate_batch = multiple
        || selection > 1
        || (single_loaded_stl_slice && !args.arrange.disabled())
        || clone_objects::active(args);
    let orient = args.orient == Some(1);
    let inputs::LoadedModels {
        mesh,
        mut models,
        mut imported,
        single_input,
        filename,
    } = inputs::load_models(args, &output, plate_batch, &filament_ids, admission)?;
    let filename = filename.as_str();
    #[cfg(target_os = "linux")]
    pipe.loading_finished();
    before_slice(args, &output)?;
    if args.selection.is_none() && args.export_settings.is_none() {
        context::slicedata_load_only(&output, strict_mode)?;
        #[cfg(target_os = "linux")]
        pipe.finish_project();
        return Ok(());
    }
    crate::failure::technology_without_presets(args, &output)?;
    repetitions::admit(args, &output)?;
    if args.repair == Some(true) {
        let repair_error = |error| {
            slice_error_to_failure(
                error,
                &output,
                #[cfg(target_os = "linux")]
                0,
            )
        };
        for model in &mut models {
            if let ares_core::CliModel::Stl(stl) = model {
                stl.repair_volume().map_err(repair_error)?;
            }
        }
        if let Some(imported) = imported.as_mut() {
            imported.repair_volume().map_err(repair_error)?;
        }
    }
    let info_text = if args.info {
        Some(info_text(args, &output, &models, &imported, &single_input)?)
    } else {
        None
    };
    let mut pending_info_before = info_before_slice.then_some(info_text.as_deref()).flatten();
    let help_between = args.actions.help_between_info_and_slice();
    let mut emit_info_before = || -> Result<(), CliFailure> {
        if let Some(text) = pending_info_before.take() {
            crate::cli_info::print_text(text)?;
            if help_between {
                crate::args::print_help();
            }
        }
        Ok(())
    };
    let mut sliced_plate = SlicedPlate::default();
    let validation_warnings = context::ValidationWarnings::new();
    #[cfg(target_os = "linux")]
    let mut log_validation_warning = validation_warnings.callback(&pipe);
    #[cfg(not(target_os = "linux"))]
    let mut log_validation_warning = validation_warnings.callback();
    let log_slicedata = validation_warnings.slicedata_fallback();
    let context = crate::custom_gcodes::load_direct_stl(context::base(args), args, &output)?
        .with_validation_warning(&mut log_validation_warning)
        .with_cli_slicedata_fallback(&log_slicedata);
    let (mut export_after, mut completed) = (None, Vec::new());
    let output_name = std::cell::RefCell::new(None);
    let context = crate::gcode_file_sink::with_output(context, (filename, &output), &output_name);
    let limit = args.mstpp.last().copied().unwrap_or_default();
    let no_check = args.slice_no_check();
    let mut timer = None;
    let plates = if !has_loaded_presets && !multiple && !mesh && args.export_settings.is_none() {
        crate::downward::reject_stl_targets(&args.project_actions, &output)?;
        emit_info_before()?;
        if selection > 1 {
            Vec::new()
        } else {
            timer = time_limit::SliceTimer::start(limit);
            #[cfg(target_os = "linux")]
            let mut progress = pipe.prepare_slice();
            #[cfg(target_os = "linux")]
            let context = crate::progress_pipe::with_callback(context, &mut progress);
            let processed = if let Some(imported) = &imported {
                ares_core::slice_imported_stl_with_defaults_processed_with_overrides(
                    imported,
                    (&mut sliced_plate, args.export_statistics),
                    &args.print_overrides,
                    context,
                )
                .await
            } else if args.repair == Some(true) {
                return Err(slice_error_to_failure(
                    SliceError::UnsupportedProjectFeature(
                        "--repair requires an imported model on this route".into(),
                    ),
                    &output,
                    #[cfg(target_os = "linux")]
                    0,
                ));
            } else {
                ares_core::slice_cli_stl_with_defaults_processed_with_overrides(
                    single_input.as_slice(),
                    filename,
                    (&mut sliced_plate, args.export_statistics),
                    &args.print_overrides,
                    context,
                )
                .await
            };
            validation_warnings.flush(&mut args.diagnostics);
            let processed = processed.map_err(|error| {
                plates::slice_failure(
                    (&args.inputs[0], &output),
                    (&mut args.diagnostics, no_check),
                    error,
                    (1, Some(&sliced_plate)),
                    output_name.borrow().as_ref(),
                )
            })?;
            vec![SlicedStlPlate {
                id: 1,
                processed,
                report: std::mem::take(&mut sliced_plate),
            }]
        }
    } else {
        let (settings_files, filament_files, loaded_sources) =
            inputs::read_presets(args, &output, warnings)?;
        let settings = as_load_settings_files(&settings_files);
        let mut filaments = as_load_settings_files(&filament_files);
        if args.load_defaultfila && !filaments.is_empty() {
            let first = filaments
                .iter()
                .copied()
                .find(|file| !file.label.is_empty())
                .ok_or_else(|| CliFailure::invalid_preset_file(&output))?;
            for file in filaments.iter_mut().filter(|file| file.label.is_empty()) {
                *file = first;
            }
        }
        crate::downward::reject_stl_targets(&args.project_actions, &output)?;
        if let Some(destination) = args.export_settings.clone() {
            let load_request = LoadSettingsRequest {
                loaded_sources: Some(&loaded_sources),
                settings: &settings,
                filaments: &filaments,
                overrides: &args.print_overrides,
            };
            let json = if models.is_empty() {
                ares_core::export_stl_settings(single_input.as_slice(), filename, load_request)
            } else {
                ares_core::export_cli_models_settings(&models, filename, load_request)
            }
            .map_err(|error| export_settings::settings_failure(error, args, &output, &destination));
            if args.selection.is_none() {
                settings_export::write(&destination, &json?)?;
                #[cfg(target_os = "linux")]
                crate::result_json::write_plate_batch(
                    &output,
                    (0, strict_mode),
                    warnings.take(),
                    (&[], &[]),
                    &[],
                );
                #[cfg(target_os = "linux")]
                pipe.finish_project();
                return Ok(());
            } else if export_before_slice {
                settings_export::write(&destination, &json?)?;
            } else {
                export_after = Some((destination, json));
            }
        }
        #[cfg(target_os = "linux")]
        let mut progress = pipe.begin_slice();
        #[cfg(target_os = "linux")]
        let context = crate::progress_pipe::with_callback(context, &mut progress);
        let request = LoadSettingsSliceRequest {
            filename,
            catalog_json: None,
            loaded_sources: Some(&loaded_sources),
            uptodate: args.uptodate,
            settings: &settings,
            filaments: &filaments,
            plate: None,
            overrides: &args.print_overrides,
            placement: args
                .arrange
                .placement(multiple || single_loaded_stl_slice || mesh),
            orient,
            sliced_plate: &mut sliced_plate,
        };
        if models.is_empty() {
            timer = time_limit::SliceTimer::start(limit);
            let processed = if let Some(imported) = &imported {
                ares_core::slice_imported_stl_with_load_settings_processed(
                    imported,
                    request,
                    GenerationMetadata::default(),
                    context,
                    args.export_statistics,
                )
                .await
            } else if args.repair == Some(true) {
                // CAD inputs never enter the import path above; refuse
                // loudly instead of slicing the byte-reparsed model.
                return Err(slice_error_to_failure(
                    SliceError::UnsupportedProjectFeature(
                        "--repair requires an imported model on this route".into(),
                    ),
                    &output,
                    #[cfg(target_os = "linux")]
                    0,
                ));
            } else {
                ares_core::slice_with_load_settings_processed(
                    single_input.as_slice(),
                    request,
                    GenerationMetadata::default(),
                    context,
                    args.export_statistics,
                )
                .await
            };
            validation_warnings.flush(&mut args.diagnostics);
            if let Err(error) = &processed
                && !crate::failure::is_preset_stage_error(error)
            {
                emit_info_before()?;
            }
            let processed = processed.map_err(|error| {
                plates::slice_failure(
                    (&args.inputs[0], &output),
                    (&mut args.diagnostics, no_check),
                    error,
                    (1, Some(&sliced_plate)),
                    output_name.borrow().as_ref(),
                )
            })?;
            vec![SlicedStlPlate {
                id: 1,
                processed,
                report: std::mem::take(&mut sliced_plate),
            }]
        } else {
            let has_complete_presets = !settings.is_empty() && !filaments.is_empty();
            let context = context
                .with_cli_arrange_rotations(has_complete_presets && args.arrange.allow_rotations)
                .with_cli_align_to_y_axis(
                    args.arrange
                        .align_to_y_axis
                        .filter(|_| multiple && has_complete_presets),
                );
            let system_catalog = plates::saved_catalog(args, &models)?;
            let arranged = plates::slice_arranged(
                (&args.inputs[0], &output),
                (
                    &mut args.diagnostics,
                    no_check,
                    strict_mode,
                    args.export_statistics,
                ),
                (models, request, system_catalog.as_ref(), selection, context),
                (limit, &mut emit_info_before),
                &mut completed,
            );
            validation_warnings.flush(&mut args.diagnostics);
            arranged?;
            Vec::new()
        }
    };
    for plate in plates {
        plates::publish(
            (&args.inputs[0], &output),
            (&mut args.diagnostics, no_check, strict_mode),
            plate,
            (args.export_statistics, timer),
            &mut completed,
        )?;
    }
    for (plate, report) in &completed {
        crate::slice_cache::export(
            args.slice_export_slicedata(),
            *plate,
            &output,
            report,
            args.diagnostics.debug_level() >= 4,
        )?;
    }
    emit_info_before()?;
    let plate = selection.max(1);
    after_slice(args, &output, plate, &sliced_plate, &mut completed)?;
    if !info_before_slice && let Some(text) = &info_text {
        crate::cli_info::print_text(text)?;
    }
    if let Some((destination, json)) = export_after {
        settings_export::write(&destination, &json?)?;
    }
    #[cfg(target_os = "linux")]
    pipe.finish();
    #[cfg(target_os = "linux")]
    plates::write_result(
        &output,
        (selection, strict_mode),
        warnings.take(),
        &sliced_plate,
        &completed,
    );
    Ok(())
}
