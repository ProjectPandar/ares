use std::path::Path;

use ares_core::{
    GenerationMetadata, LoadSettingsRequest, LoadSettingsSliceRequest, SliceError, SlicedPlate,
    SlicedStlPlate,
};

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slicedata::SliceOutcome},
    preset_sources::as_load_settings_files,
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
    let precheck = args.cli_precheck;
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
    if args.export_settings.is_some() {
        export_settings::admit_export_input(args)?;
    }
    if args.inputs.len() == 1 && crate::input_extension(&args.inputs[0]).as_deref() == Some("3mf") {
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
    if args.inputs.is_empty() && args.export_settings.is_none() {
        return Ok(None);
    }
    let multiple = args.inputs.len() > 1;
    let has_loaded_presets = args.load_settings.is_some() || args.load_filaments.is_some();
    // OrcaSlicer.cpp:5084–5152,5268–5286,5343–5357: transform, orient, then arrange.
    let single_loaded_stl_slice = has_loaded_presets && inputs::selects_single_stl(args);
    let orient = args.effective_orient();
    let plate_batch = multiple
        || (orient && !has_loaded_presets)
        || selection > 1
        || (single_loaded_stl_slice && !args.arrange.disabled())
        || clone_objects::active(args)
        || !args.saved_transform.ordered().is_empty();
    let inputs::LoadedModels {
        mesh,
        mut models,
        imported,
        single_input,
        filename,
    } = inputs::load_models(args, &output, plate_batch, &filament_ids, admission)?;
    let filename = filename.as_str();
    let bbl_like = matches!(
        models.as_slice(),
        [ares_core::CliModel::Amf {
            use_inches: true,
            ..
        }]
    );
    crate::failure::technology_without_presets(args, &output)?;
    if args.uptodate && args.load_settings.is_none() {
        args.diagnostics.variant_misses(None, (&[], None));
    }
    repetitions::admit_model(args, &output, bbl_like && selection == 1)?;
    let mut sliced_plate = SlicedPlate::default();
    let validation_warnings = context::ValidationWarnings::new();
    #[cfg(target_os = "linux")]
    let mut log_validation_warning = validation_warnings.callback(pipe);
    #[cfg(not(target_os = "linux"))]
    let mut log_validation_warning = validation_warnings.callback();
    let log_slicedata = validation_warnings.slicedata_fallback();
    let gcode = crate::diagnostics::GcodeRecorder::new(args.outputdir.clone());
    let log_gcode = gcode.callback();
    let saved_diagnostics = std::cell::RefCell::new(Vec::new());
    let log_saved = |event| saved_diagnostics.borrow_mut().push(event);
    let ordered_transforms = args.saved_transform.ordered().to_vec();
    let context = crate::custom_gcodes::load_direct_stl(
        context::base(args).with_cli_saved_transforms(&ordered_transforms),
        args,
        &output,
    )?
    .with_validation_warning(&mut log_validation_warning)
    .with_cli_slicedata_fallback(&log_slicedata)
    .with_gcode_diagnostic(&log_gcode)
    .with_saved_project_diagnostic(&log_saved)
    .with_cli_path_conflict_check();
    let mut completed = Vec::new();
    let output_name = std::cell::RefCell::new(None);
    let context = crate::gcode_file_sink::with_output(context, (filename, &output), &output_name);
    let limit = args.mstpp.last().copied().unwrap_or_default();
    let no_check = args.slice_no_check();
    let mut timer = None;
    let plates = if models.is_empty()
        && !has_loaded_presets
        && !orient
        && !multiple
        && !mesh
        && args.export_settings.is_none()
    {
        args.diagnostics.log_cli_palette_diagnostics(
            crate::diagnostics::CliPaletteDiagnostics {
                settings: &[],
                filaments: &[],
                loaded_sources: None,
                report: &output,
            },
            &args.print_overrides,
        )?;
        crate::downward::reject_stl_targets(&args.project_actions, &output, warnings)?;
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
            if precheck && matches!(&processed, Err(SliceError::CliPrecheckComplete)) {
                return Ok(None);
            }
            gcode.flush(&mut args.diagnostics);
            validation_warnings.flush(&mut args.diagnostics);
            for event in saved_diagnostics.borrow_mut().drain(..) {
                args.diagnostics.saved_project_diagnostic(event);
            }
            let processed = processed.map_err(|error| {
                plates::slice_failure(
                    (&args.inputs[0], &output),
                    (&mut args.diagnostics, no_check),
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
        args.diagnostics.bed_default_warning(
            &args.print_overrides,
            !args.print_overrides.has_override("curr_bed_type"),
            crate::preset_sources::has_named_machine(&settings, &loaded_sources),
        );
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
        if admission.project().is_none() {
            args.diagnostics.log_cli_palette_diagnostics(
                crate::diagnostics::CliPaletteDiagnostics {
                    settings: &settings,
                    filaments: &filaments,
                    loaded_sources: Some(&loaded_sources),
                    report: &output,
                },
                &args.print_overrides,
            )?;
        }
        crate::downward::reject_stl_targets(&args.project_actions, &output, warnings)?;
        if let Some(destination) = args.export_settings.clone() {
            let placement = args.arrange.placement_for_model(true, bbl_like, false);
            let load_request = LoadSettingsRequest {
                loaded_sources: Some(&loaded_sources),
                settings: &settings,
                filaments: &filaments,
                overrides: &args.print_overrides,
            };
            let fit_tower = args.export_settings_after_slice;
            let json = if models.is_empty() {
                ares_core::export_cli_stl_settings(
                    Vec::new(),
                    filename,
                    load_request,
                    (
                        placement,
                        orient,
                        (args.arrange.allow_rotations, args.arrange.align_to_y_axis),
                        fit_tower,
                    ),
                    (args.saved_transform.ordered(), args.uptodate),
                )
            } else {
                ares_core::export_cli_stl_settings(
                    std::mem::take(&mut models),
                    filename,
                    load_request,
                    (
                        placement,
                        orient,
                        (args.arrange.allow_rotations, args.arrange.align_to_y_axis),
                        fit_tower,
                    ),
                    (args.saved_transform.ordered(), args.uptodate),
                )
            }
            .map_err(|error| export_settings::settings_failure(error, args, &output, &destination));
            export_settings::write_oriented(args, &destination, &json?)?;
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
            placement: args.arrange.placement_for_model(
                multiple || single_loaded_stl_slice || mesh,
                bbl_like,
                repetitions::active(args.repetitions),
            ),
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
            if precheck && matches!(&processed, Err(SliceError::CliPrecheckComplete)) {
                return Ok(None);
            }
            gcode.flush(&mut args.diagnostics);
            validation_warnings.flush(&mut args.diagnostics);
            for event in saved_diagnostics.borrow_mut().drain(..) {
                args.diagnostics.saved_project_diagnostic(event);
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
                limit,
                (&mut completed, &saved_diagnostics),
            );
            gcode.flush(&mut args.diagnostics);
            validation_warnings.flush(&mut args.diagnostics);
            arranged?;
            Vec::new()
        }
    };
    if precheck {
        return Ok(None);
    }
    for plate in plates {
        plates::publish(
            (&args.inputs[0], &output),
            (&mut args.diagnostics, no_check, strict_mode),
            plate,
            (args.export_statistics, timer),
            (&mut completed, &saved_diagnostics),
        )?;
    }
    plates::export_slicedata(args, &output, &completed)?;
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
    if completed.is_empty() {
        return Ok(Some(SliceOutcome::unreported(warnings, upward_machines)));
    }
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
