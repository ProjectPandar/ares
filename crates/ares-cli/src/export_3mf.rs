use std::path::Path;

use ares_core::SliceError;

use crate::{
    CliFailure,
    args::DirectSliceArgs,
    preset_sources::{ExportPresets, as_load_settings_files, take_cli_config_overrides},
};
mod archive;
mod assemble;
mod errors;
mod model;
mod models;
mod options;
mod plain;
mod preflight;
mod route;
mod saved;
mod stl;
use model::version_report;
use options::{ExportReports, ExportSliceOptions, unsupported_option};
use preflight::admitted_models;

pub(super) async fn run_direct(
    args: &mut DirectSliceArgs,
    output: &Path,
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
    pipe: &crate::progress_pipe::ProgressPipe,
) -> Result<(), CliFailure> {
    let output = archive::destination(output, args.outputdir.as_deref());
    if args.assemble {
        return assemble::run_direct(args, &output, warnings, admission, pipe).await;
    }
    let version_report = version_report(args);
    crate::settings_export::reject_export_stdout_conflicts(args, &version_report)?;
    let route::Route {
        obj_input,
        amf_input,
        amf_sliced,
        stl,
        sliced,
        stl_unsliced,
        stl_selected,
        arranged_stl,
        plain_multi,
        plain_multi_unsliced,
        plain_multi_sliced,
        placement,
        orient_stl,
        multi,
    } = route::Route::new(args);
    args.diagnostics.startup_version();
    preflight::admit_clones(args, &version_report)?;
    let input_paths = args.inputs.clone();
    let models = admitted_models(&input_paths, &version_report, &output, admission)?;
    let technology = crate::failure::technology_without_presets(args, &version_report);
    let failed = |detail| {
        CliFailure::project_export_with_destination(&version_report, &output, false, detail)
    };
    if args.inputs.len() != 1 && !multi {
        let presets = crate::inspect_load::load_optional_presets(args, &version_report)?;
        if admission.project().is_some() {
            let _ = admission.take_models(args, &version_report, presets.as_ref())?;
        }
        if args.inputs.is_empty() {
            return Err(CliFailure::project_export_empty(&version_report, &output));
        }
        return Err(failed(
            "3MF export requires exactly one input model".to_owned(),
        ));
    }
    crate::preset_sources::apply_default_filament(
        &mut args.load_filaments,
        args.load_defaultfila,
        &version_report,
    )?;
    if let [(input, filename)] = models.as_slice()
        && !sliced
        && crate::input_extension(Path::new(filename)).as_deref() == Some("3mf")
    {
        crate::check_positional_project_version(input, args.allow_newer_file, &version_report)?;
    }
    let import_error = |error, inputs: &[std::path::PathBuf]| {
        model::import_error(error, inputs, &output, &version_report)
    };
    let saved_input = !stl
        && models.len() == 1
        && crate::input_extension(Path::new(models[0].1)).as_deref() == Some("3mf")
        && ares_core::is_saved_project_input(&models[0].0, models[0].1);
    let plain_3mf = !stl
        && models.len() == 1
        && crate::input_extension(Path::new(models[0].1)).as_deref() == Some("3mf")
        && !saved_input;
    let obj_unsliced = (obj_input || amf_input) && args.selection.is_none_or(|plate| plate > 1);
    if sliced && !stl && !amf_sliced && !saved_input && !plain_3mf && !plain_multi && !obj_unsliced
    {
        return Err(failed(
            "--slice with --export-3mf supports 3MF, STL, OBJ, AMF, and DRC inputs".to_owned(),
        ));
    }
    let plain_range_unsliced = plain_3mf && args.selection.is_some_and(|plate| plate > 1);
    let unsliced_project_route =
        !stl && (!sliced || plain_range_unsliced || plain_multi_unsliced || obj_unsliced);
    let orient_saved = args.orient == Some(1) && unsliced_project_route;
    let arrange_saved =
        unsliced_project_route && saved::auto_arrange_saved(args, stl, sliced, &models);
    #[cfg(target_os = "linux")]
    let mut unsliced_export =
        !sliced || stl_unsliced || plain_range_unsliced || plain_multi_unsliced || obj_unsliced;
    #[cfg(not(target_os = "linux"))]
    let unsliced_export =
        !sliced || stl_unsliced || plain_range_unsliced || plain_multi_unsliced || obj_unsliced;
    let plain_input = plain_3mf || plain_multi || obj_unsliced;
    let saved_zero = saved_input && args.selection == Some(0);
    let mut upward_report = Vec::new();
    let mut downward_report = Vec::new();
    let mut downward_failure: Option<CliFailure> = None;
    let unsliced_project = if !stl
        && (!sliced || plain_range_unsliced || plain_multi_unsliced || obj_unsliced)
        && !models.is_empty()
    {
        let project = if plain_multi {
            let refs: Vec<(&[u8], &str)> = models
                .iter()
                .map(|(input, filename)| (input.as_slice(), *filename))
                .collect();
            ares_core::CliUnsliced3mf::admit_many(&refs)
        } else if models.len() == 1 {
            ares_core::CliUnsliced3mf::admit(&models[0].0, models[0].1)
        } else {
            return Err(failed(
                "3MF export requires exactly one input model".to_owned(),
            ));
        }
        .map_err(|error| import_error(error, &args.inputs))?
        .with_plate(args.selection.and_then(|plate| u32::try_from(plate).ok()));
        warnings.record(&args.inputs[0], &version_report, project.substitutions());
        let transforms = args.saved_transform.ordered().to_vec();
        Some(
            project
                .with_min_save(args.min_save)
                .with_enable_timelapse(args.enable_timelapse)
                .with_model_metadata(&args.model_metadata())
                .with_clone_objects(&args.clone_objects)
                .with_load_filament_ids(&args.load_filament_ids)
                .with_object_options(transforms, args.ensure_on_bed == Some(true)),
        )
    } else if saved_input && let Some(project) = admission.project() {
        warnings.record(&args.inputs[0], &version_report, project.substitutions());
        None
    } else {
        None
    };
    let first_saved_multi = plain_multi_sliced
        && !models.is_empty()
        && crate::input_extension(Path::new(models[0].1)).as_deref() == Some("3mf")
        && ares_core::is_saved_project_input(&models[0].0, models[0].1);
    let files = if stl || amf_sliced || (plain_multi_sliced && !first_saved_multi) {
        ExportPresets::load_stl(args, &version_report, Some(&mut *warnings))?
    } else {
        let mut ctx = crate::preset_sources::PresetReadContext::new(
            args.datadir.as_deref(),
            &version_report,
            Some(&mut args.diagnostics),
            Some(&mut *warnings),
        );
        ExportPresets::load(
            args.datadir.as_deref(),
            args.load_settings.as_deref().unwrap_or_default(),
            args.load_filaments.as_deref().unwrap_or_default(),
            &mut ctx,
        )?
    };
    let overrides = take_cli_config_overrides(args)?;
    let settings = as_load_settings_files(&files.settings);
    let filaments = as_load_settings_files(&files.filaments);
    let presets = files.request(&settings, &filaments, &overrides);
    let mut sliced_plate = ares_core::SlicedPlate::default();
    let mut completed = Vec::new();
    let archive = if plain_3mf && sliced && !plain_range_unsliced {
        let (bytes, filename) = models.into_iter().next().unwrap();
        let filename = filename.to_owned();
        plain::export(
            args,
            (bytes, &filename, admission.take()),
            presets,
            (&overrides, &mut sliced_plate, pipe),
            (&version_report, warnings),
        )?
    } else if plain_multi_sliced || amf_sliced {
        models::run_models(models::ModelRun {
            args,
            inputs: &models,
            admission: Some(admission),
            presets: (presets, &overrides),
            placement,
            orient: orient_stl,
            technology,
            first_saved_multi,
            outputs: models::SliceOutputs {
                sliced_plate: &mut sliced_plate,
                completed: &mut completed,
                upward_report: &mut upward_report,
                pipe,
                version_report: &version_report,
                warnings: &mut *warnings,
            },
        })?
    } else if stl {
        let catalog = if sliced
            && (!stl_selected || (multi && args.selection.is_some_and(|plate| plate > 1)))
        {
            let resources = crate::installed_resources::resolve(None)?;
            crate::project_presets::sliced_export_catalog(&resources, None, None)?
        } else {
            None
        };
        if let Some(message) = args.saved_transform.take_ground_error() {
            return Err(crate::direct_stl::ground::parse_failure_logged(
                message,
                &version_report,
                &mut args.diagnostics,
            ));
        }
        let filename = models[0].1;
        let metadata = args.model_metadata();
        let export_slicedata = args.slice_export_slicedata().map(Path::to_path_buf);
        let load_slicedata = args.slice_load_slicedata().map(Path::to_path_buf);
        let tab_slicedata = args.diagnostics.debug_level() >= 4;
        let strict = args.strict_enabled();
        match stl::import_models(models, args.saved_transform.ordered(), obj_input) {
            Ok(imported) => {
                let imported = stl::apply_object_options(imported, args, &version_report)?;
                technology?;
                crate::direct_stl::repetitions::admit(args, &version_report)?;
                if args.uptodate {
                    args.diagnostics
                        .variant_misses(None, (presets.settings, presets.loaded_sources));
                }
                stl::export_stl(
                    (filename, imported),
                    (presets, &overrides),
                    (
                        args.selection,
                        placement,
                        orient_stl,
                        &args.arrange,
                        args.uptodate,
                        args.enable_timelapse,
                    ),
                    (
                        &mut sliced_plate,
                        &mut completed,
                        stl::PlateGate {
                            directory: args.outputdir.as_deref(),
                            report: &version_report,
                            no_check: args.slice_no_check(),
                            strict,
                            allow_mix_temp: args.allow_mix_temp,
                        },
                        &mut args.diagnostics,
                        &mut *warnings,
                    ),
                    ExportSliceOptions {
                        actions: &args.project_actions,
                        report: &version_report,
                        export_slicedata: export_slicedata.as_deref(),
                        load_slicedata: load_slicedata.as_deref(),
                        tab_slicedata,
                        export_statistics: args.export_statistics,
                        min_save: args.min_save,
                        catalog: catalog.as_ref(),
                        model_metadata: &metadata,
                        pipe,
                        cli_repetitions: args.repetitions.unwrap_or(1),
                    },
                )
                .await?
            }
            Err(error) => Err(error),
        }
    } else if let Some(project) = unsliced_project {
        let identity = admission
            .project()
            .and_then(|project| project.saved_printer_identity());
        let (targets, failure) = match crate::downward::load(
            &args.project_actions,
            &version_report,
            (identity.as_ref(), None),
            warnings,
        ) {
            Ok(targets) => (targets, None),
            Err(failure) => (Vec::new(), Some(failure)),
        };
        downward_failure = failure;
        if let Some(saved) = admission.project().and_then(|project| project.project()) {
            downward_report = saved.check_downward(args.selection.unwrap_or(0), &targets);
        }
        let source = project
            .upward_source()
            .map_err(|error| failed(error.to_string()))?;
        let (refresh, catalog) = crate::native_refresh::load_whole_project(
            args,
            (project.is_bbl_family_3mf(), source),
            &presets,
            &version_report,
        )?;
        upward_report = crate::compatible_machine::export_upward(source, refresh.as_ref())?;
        let uptodate = args.uptodate;
        let skip_modified_gcodes = args.project_actions.skip_modified_gcodes;
        let arrange_flags = (
            arrange_saved,
            args.arrange.disabled(),
            args.arrange.allow_rotations,
            args.arrange.allow_multicolor_oneplate,
            args.arrange.align_to_y_axis,
        );
        let diagnostics = std::cell::RefCell::new(&mut args.diagnostics);
        let log_bed = |old, new| diagnostics.borrow_mut().bed_reduction(old, new);
        project
            .with_repetitions(args.repetitions.unwrap_or(1), downward_failure.is_some())
            .export_with_refresh_and_overrides_diagnostics(
                (presets, &overrides),
                refresh.as_ref(),
                catalog.as_ref(),
                (
                    uptodate,
                    skip_modified_gcodes,
                    crate::orientation::diagnostic(orient_saved),
                    arrange_flags,
                    Some(&log_bed),
                ),
            )
            .map(|(bytes, events)| {
                args.diagnostics.saved_project_diagnostics(events);
                bytes
            })
    } else {
        let (bytes, filename) = models.into_iter().next().unwrap();
        let filename = filename.to_owned();
        saved::export(
            args,
            (&bytes, &filename),
            presets,
            &version_report,
            (
                ExportReports {
                    upward: &mut upward_report,
                    downward: &mut downward_report,
                    completed: &mut completed,
                    warnings,
                },
                &overrides,
                pipe,
            ),
        )?
    }
    .map_err(|err| {
        if matches!(err, SliceError::CliValidationComplete)
            && let Some(failure) = downward_failure.take()
        {
            return failure
                .with_upward_report(std::mem::take(&mut upward_report))
                .with_downward_report(std::mem::take(&mut downward_report));
        }
        errors::map_export_error(
            err,
            errors::ExportErrorContext {
                args,
                output: &output,
                version_report: &version_report,
                sliced,
                stl,
                stl_selected,
                saved_zero,
                plain_sliced: plain_3mf && !plain_range_unsliced,
                multi_sliced: plain_multi_sliced || amf_sliced,
                unsliced_export,
                upward_report: std::mem::take(&mut upward_report),
                downward_report: std::mem::take(&mut downward_report),
            },
        )
    })?;
    #[cfg(target_os = "linux")]
    if (plain_multi_sliced || amf_sliced) && completed.is_empty() {
        unsliced_export = true;
    }
    pipe.export_milestones();
    if !archive::publish(&output, &archive, &mut args.diagnostics) {
        if sliced && !stl_selected && (plain_input || (stl && !arranged_stl)) {
            completed.push((1, sliced_plate));
        }
        return Err(archive::failure(&output, &version_report, completed)
            .with_upward_report(upward_report)
            .with_downward_report(downward_report));
    }
    #[cfg(target_os = "linux")]
    model::finish_success(
        args,
        &version_report,
        warnings,
        (
            stl,
            stl_unsliced,
            arranged_stl,
            plain_input,
            unsliced_export,
        ),
        options::ExportSuccessReports {
            upward: &upward_report,
            downward: &downward_report,
            sliced_plate,
            completed: &completed,
        },
    );
    Ok(())
}
