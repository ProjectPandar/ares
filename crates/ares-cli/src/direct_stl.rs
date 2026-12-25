use std::{io, path::Path};

use ares_core::{
    GenerationMetadata, LoadSettingsRequest, LoadSettingsSliceRequest, SliceError, SlicedPlate,
    SlicedStlPlate,
};

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slice_error_to_failure, slicedata::SliceOutcome},
    preset_sources::as_load_settings_files,
    settings_export,
};

pub(crate) mod arrange;
pub(crate) mod assemble;
pub(crate) mod clone_objects;
mod context;
pub(crate) mod export_settings;
pub(crate) mod filament_ids;
pub(crate) mod ground;
mod inputs;
use filament_ids::FilamentIds;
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
    pipe: &crate::progress_pipe::ProgressPipe,
    write_report: bool,
) -> Result<Option<SliceOutcome>, CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = (pipe, write_report);
    let dir = args.outputdir.as_deref().unwrap_or_else(|| Path::new(""));
    let (output, saved_slice, strict_mode) = (
        dir.join("plate_1.gcode"),
        args.saved_project_slice(),
        args.strict_enabled(),
    );
    if !saved_slice {
        ground::check_early_ground(args, &output)?;
    }
    args.reject_strict_no_check(&output)?;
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
        return crate::direct_project::run(args, warnings, admission, pipe)
            .await
            .map(Some);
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
        || clone_objects::active(args)
        || !args.saved_transform.ordered().is_empty();
    let orient = args.effective_orient();
    let inputs::LoadedModels {
        mesh,
        mut models,
        mut imported,
        single_input,
        filename,
    } = inputs::load_models(args, &output, plate_batch, &filament_ids, admission)?;
    let filename = filename.as_str();
    crate::failure::technology_without_presets(args, &output)?;
    if args.uptodate && args.load_settings.is_none() {
        args.diagnostics.variant_misses(None, (&[], None));
    }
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
    let mut sliced_plate = SlicedPlate::default();
    let validation_warnings = context::ValidationWarnings::new();
    #[cfg(target_os = "linux")]
    let mut log_validation_warning = validation_warnings.callback(pipe);
    #[cfg(not(target_os = "linux"))]
    let mut log_validation_warning = validation_warnings.callback();
    let log_slicedata = validation_warnings.slicedata_fallback();
    let ordered_transforms = args.saved_transform.ordered().to_vec();
    let context = crate::custom_gcodes::load_direct_stl(
        context::base(args).with_cli_saved_transforms(&ordered_transforms),
        args,
        &output,
    )?
    .with_validation_warning(&mut log_validation_warning)
    .with_cli_slicedata_fallback(&log_slicedata)
    .with_cli_path_conflict_check();
    let mut completed = Vec::new();
    let output_name = std::cell::RefCell::new(None);
    let context = crate::gcode_file_sink::with_output(context, (filename, &output), &output_name);
    let limit = args.mstpp.last().copied().unwrap_or_default();
    let no_check = args.slice_no_check();
    let mut timer = None;
    let plates = if models.is_empty()
        && !has_loaded_presets
        && !multiple
        && !mesh
        && args.export_settings.is_none()
    {
        crate::downward::reject_stl_targets(&args.project_actions, &output)?;
        if selection > 1 {
            Vec::new()
        } else {
            timer = time_limit::SliceTimer::start(limit);
            let mut progress = pipe.prepare_slice();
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
                    &mut args.diagnostics,
                    args.arrange.empty_volume(error),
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
        if args.uptodate && !settings.is_empty() {
            let files = (&*settings, Some(&loaded_sources));
            args.diagnostics.variant_misses(None, files);
        }
        crate::downward::reject_stl_targets(&args.project_actions, &output)?;
        if let Some(destination) = args.export_settings.clone() {
            let placement = args.arrange.placement(true);
            let load_request = LoadSettingsRequest {
                loaded_sources: Some(&loaded_sources),
                settings: &settings,
                filaments: &filaments,
                overrides: &args.print_overrides,
            };
            let json = if models.is_empty() {
                ares_core::export_stl_settings(single_input.as_slice(), filename, load_request)
            } else {
                ares_core::export_cli_stl_settings(
                    std::mem::take(&mut models),
                    filename,
                    load_request,
                    (
                        placement,
                        orient,
                        (args.arrange.allow_rotations, args.arrange.align_to_y_axis),
                    ),
                    args.saved_transform.ordered(),
                )
            }
            .map_err(|error| export_settings::settings_failure(error, args, &output, &destination));
            settings_export::write(&destination, &json?)?;
            #[cfg(target_os = "linux")]
            if write_report {
                crate::result_json::write_plate_batch(
                    &output,
                    (0, strict_mode),
                    warnings.take(),
                    (&[], &[]),
                    &[],
                );
            }
            return Ok(None);
        }
        let mut progress = pipe.begin_slice();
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
            let processed = processed.map_err(|error| {
                plates::slice_failure(
                    (&args.inputs[0], &output),
                    &mut args.diagnostics,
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
                limit,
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
    pipe.plate_finished();
    let upward_machines = if !sliced_plate.upward_machines.is_empty() {
        sliced_plate.upward_machines.clone()
    } else {
        completed
            .iter()
            .find_map(|(_, report)| {
                (!report.upward_machines.is_empty()).then(|| report.upward_machines.clone())
            })
            .unwrap_or_default()
    };
    #[cfg(target_os = "linux")]
    let outcome_warnings = warnings.take();
    #[cfg(target_os = "linux")]
    if write_report {
        plates::write_result(
            &output,
            (selection, strict_mode),
            outcome_warnings.clone(),
            &sliced_plate,
            &completed,
        );
    }
    let outcome = SliceOutcome::new(
        completed,
        #[cfg(target_os = "linux")]
        outcome_warnings,
        upward_machines,
        Vec::new(),
    );
    Ok(Some(outcome))
}
