use std::{io, path::Path};

use ares_core::{
    GenerationMetadata, LoadSettingsRequest, LoadSettingsSliceRequest, SliceError, SlicedPlate,
    SlicedStlPlate, SlicerContext,
};

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slice_error_to_failure},
    preset_sources::{as_load_settings_files, read_setting_files},
    settings_export,
};

pub(crate) mod arrange;

pub(crate) mod clone_objects;
mod export_settings;
pub(crate) mod filament_ids;
pub(crate) mod ground;
mod info;
mod inputs;
use info::info_text;
pub(crate) mod orient;
mod plates;
pub(crate) mod repetitions;
pub(crate) mod skip_objects;
pub(crate) mod time_limit;

pub(crate) use ground::DirectGroundArgs;

pub(super) async fn run(
    mut args: DirectSliceArgs,
    export_before_slice: bool,
    info_before_slice: bool,
    warnings: &mut crate::PositionalWarnings,
) -> Result<(), CliFailure> {
    let dir = args.outputdir.as_deref().unwrap_or_else(|| Path::new(""));
    let output = dir.join("plate_1.gcode");
    #[cfg(target_os = "linux")]
    let pipe = crate::progress_pipe::ProgressPipe::start_direct(&args)?;
    let ground_face = args.ground.selection(&output)?;
    if args.no_check && args.strict {
        return Err(CliFailure::strict_no_check(
            #[cfg(target_os = "linux")]
            &output,
        ));
    }
    if let Some(destination) = args.export_settings.clone() {
        let saved_input = (args.inputs.len() == 1).then(|| args.inputs[0].clone());
        if let Some(input) = saved_input.as_deref()
            && args.selection.is_none()
            && input
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
        {
            args.diagnostics.startup_version();
            let overrides = crate::preset_sources::take_cli_config_overrides(&mut args)?;
            return settings_export::run(input, &destination, &mut args, &overrides, warnings);
        }
        export_settings::reject_stdout_conflicts(&destination, &args, &output)?;
    }
    args.diagnostics.startup_version();
    clone_objects::admit(&args, &output)?;
    let filament_ids = filament_ids::admit(&args, &output)?;
    if args.export_settings.is_some()
        && (args.inputs.len() != 1
            || args.inputs[0].extension().is_none_or(|ext| ext != "stl")
            || args.load_settings.is_none()
            || args.load_filaments.is_none())
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "--export-settings requires a saved 3MF project or one STL with loaded presets",
        )
        .into());
    }
    if args.inputs.len() == 1 && args.inputs[0].extension().is_some_and(|ext| ext == "3mf") {
        if args.convert_unit {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "--convert-unit requires STL input",
            )
            .into());
        }
        return crate::direct_project::run(args, warnings).await;
    }
    let selection = match inputs::slice_selection(&args, &output) {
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
    let single_loaded_stl_slice = has_loaded_presets && inputs::selects_single_stl(&args);
    let plate_batch = multiple
        || selection > 1
        || (single_loaded_stl_slice && !args.arrange.disabled())
        || clone_objects::active(&args);
    let orient = args.orient == Some(1);
    let inputs::LoadedModels {
        obj,
        mut models,
        mut imported,
        laid,
        ground_point_missed,
        single_input,
        filename,
    } = inputs::load_models(&mut args, &output, ground_face, plate_batch, &filament_ids)?;
    let filename = filename.as_str();
    #[cfg(target_os = "linux")]
    pipe.loading_finished();
    repetitions::admit(args.repetitions, &output)?;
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
    ground::admit_outcome(ground_point_missed, laid, &output, None)?;
    let info_text = if args.info {
        Some(info_text(
            &output,
            &models,
            &imported,
            &single_input,
            filename,
        )?)
    } else {
        None
    };
    if info_before_slice && let Some(text) = &info_text {
        crate::cli_info::print_text(text)?;
    }
    let mut sliced_plate = SlicedPlate::default();
    let context = crate::custom_gcodes::load_direct_stl(
        SlicerContext::new(0)
            .with_max_triangle_count(args.mtcpp.unwrap_or_default())
            .with_no_check(args.no_check),
        &args,
        &output,
    )?;
    let mut export_after = None;
    let mut completed = Vec::new();
    let context = context.with_cli_path_conflict_check();
    let output_name = std::cell::OnceCell::new();
    let context = crate::gcode_file_sink::with_output(context, (filename, &output), &output_name);
    let limit = args.mstpp.last().copied().unwrap_or_default();
    let mut timer = None;
    let plates = if !has_loaded_presets && !multiple && !obj {
        if selection > 1 {
            Vec::new()
        } else {
            timer = time_limit::SliceTimer::start(limit);
            let processed = if let Some(imported) = &imported {
                ares_core::slice_imported_stl_with_defaults_processed(
                    imported,
                    &mut sliced_plate,
                    args.export_statistics,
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
                ares_core::slice_cli_stl_with_defaults_processed(
                    &single_input,
                    filename,
                    &mut sliced_plate,
                    args.export_statistics,
                    context,
                )
                .await
            }
            .map_err(|error| {
                plates::slice_failure(
                    (&args.inputs[0], &output),
                    &mut args.diagnostics,
                    error,
                    (1, Some(&sliced_plate)),
                    output_name.get(),
                )
            })?;
            vec![SlicedStlPlate {
                id: 1,
                processed,
                report: std::mem::take(&mut sliced_plate),
            }]
        }
    } else {
        let labels = args.load_settings.as_deref().unwrap_or_default();
        let settings_files = read_setting_files(labels, &output, Some(&mut args.diagnostics))?;
        let labels = args.load_filaments.as_deref().unwrap_or_default();
        let filament_files = read_setting_files(labels, &output, Some(&mut args.diagnostics))?;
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
        let loaded_sources = crate::preset_sources::sources_for_slice(
            args.datadir.as_deref(),
            settings.iter().chain(&filaments).copied(),
            &output,
            #[cfg(target_os = "linux")]
            0,
        )?;
        if single_loaded_stl_slice {
            crate::downward::load(&args.project_actions, &output)?;
        }
        if let Some(destination) = args.export_settings.as_deref() {
            let json = ares_core::export_stl_settings(
                &single_input,
                filename,
                LoadSettingsRequest {
                    loaded_sources: Some(&loaded_sources),
                    settings: &settings,
                    filaments: &filaments,
                },
            )
            .map_err(|error| match error {
                SliceError::PresetAdmission(_) | SliceError::InvalidValuesInProject(_)
                    if args.selection.is_none()
                        && (matches!(error, SliceError::PresetAdmission(_))
                            || destination != Path::new("-")) =>
                {
                    slice_error_to_failure(
                        error,
                        &output,
                        #[cfg(target_os = "linux")]
                        0,
                    )
                }
                SliceError::ModelRead(_) => CliFailure::invalid_model_input(
                    &args.inputs[0],
                    #[cfg(target_os = "linux")]
                    &output,
                ),
                error => io::Error::other(error).into(),
            });
            if args.selection.is_none() {
                settings_export::write(destination, &json?)?;
                #[cfg(target_os = "linux")]
                crate::result_json::write_plate_batch(
                    &output,
                    (0, args.strict),
                    Vec::new(),
                    (&[], &[]),
                    &[],
                );
                return Ok(());
            } else if export_before_slice {
                settings_export::write(destination, &json?)?;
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
            uptodate: false,
            settings: &settings,
            filaments: &filaments,
            plate: None,
            overrides: &args.print_overrides,
            placement: args
                .arrange
                .placement(multiple || single_loaded_stl_slice || obj),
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
                    &single_input,
                    request,
                    GenerationMetadata::default(),
                    context,
                    args.export_statistics,
                )
                .await
            }
            .map_err(|error| {
                plates::slice_failure(
                    (&args.inputs[0], &output),
                    &mut args.diagnostics,
                    error,
                    (1, Some(&sliced_plate)),
                    output_name.get(),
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
            let system_catalog = plates::saved_catalog(&args, &models, has_loaded_presets)?;
            plates::slice_arranged(
                (&args.inputs[0], &output),
                (
                    &mut args.diagnostics,
                    args.no_check,
                    args.strict,
                    args.export_statistics,
                ),
                (models, request, system_catalog.as_ref(), selection, context),
                limit,
                &mut completed,
            )?;
            Vec::new()
        }
    };
    for plate in plates {
        plates::publish(
            &output,
            (&mut args.diagnostics, args.no_check, args.strict),
            plate,
            (args.export_statistics, timer),
            &mut completed,
        )?;
    }
    if !info_before_slice && let Some(text) = &info_text {
        crate::cli_info::print_text(text)?;
    }
    if let Some((destination, json)) = export_after {
        settings_export::write(destination, &json?)?;
    }
    #[cfg(target_os = "linux")]
    pipe.finish();
    #[cfg(target_os = "linux")]
    plates::write_result(&output, (selection, args.strict), &sliced_plate, &completed);
    Ok(())
}
