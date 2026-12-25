//! `--info` action for direct inputs without a slice/export action:
//! prints each loaded object's `ModelObject::print_info` text
//! (`OrcaSlicer.cpp:6335-6340`, `Model.cpp:2564-2603`) and records success.

mod dispatch;
mod log;

use std::path::Path;

pub(super) use dispatch::{dispatch_none, info_failure, print_text};

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, is_preset_stage_error, preset_stage_failure, slice_error_to_failure},
    preset_sources::{ExportPresets, as_load_settings_files},
};

fn project_load_failure(
    error: ares_core::SliceError,
    diagnostics: &mut crate::diagnostics::DiagnosticLog,
    report: &Path,
) -> CliFailure {
    if matches!(error, ares_core::SliceError::GroundFacePointMiss) {
        return crate::direct_stl::ground::point_miss_failure(report, Some(diagnostics));
    }
    if is_preset_stage_error(&error) {
        return preset_stage_failure(error, diagnostics, report);
    }
    slice_error_to_failure(
        error,
        report,
        #[cfg(target_os = "linux")]
        0,
    )
}

/// The project of one STL, its loaded presets checked as `OrcaSlicer.cpp:2418-3003` does.
fn stl_info_project(
    (model, filename): (ares_core::CliModel, &str),
    loaded: Option<(&ExportPresets, &ares_core::ConfigOverrides)>,
    (transforms, repair, orient, ensure_on_bed): (
        &[ares_core::CliSavedProjectTransform],
        bool,
        bool,
        bool,
    ),
) -> Result<ares_core::Project, ares_core::SliceError> {
    let Some((presets, overrides)) = loaded else {
        return ares_core::load_cli_inspect_project_from_models(
            vec![model],
            &[filename],
            (&[], &[]),
            &ares_core::ConfigOverrides::default(),
            ares_core::CliInspectOptions {
                transforms,
                repair,
                orient,
                ensure_on_bed,
                ..Default::default()
            },
        );
    };
    ares_core::load_cli_inspect_project_from_models(
        vec![model],
        &[filename],
        (
            &as_load_settings_files(&presets.settings),
            &as_load_settings_files(&presets.filaments),
        ),
        overrides,
        ares_core::CliInspectOptions {
            loaded_sources: Some(&presets.sources),
            transforms,
            repair,
            orient,
            ensure_on_bed,
            ..Default::default()
        },
    )
}

fn slice_err(error: ares_core::SliceError, report: &Path) -> CliFailure {
    slice_error_to_failure(
        error,
        report,
        #[cfg(target_os = "linux")]
        0,
    )
}

fn apply_project_info_transforms(
    project: &mut ares_core::Project,
    args: &mut DirectSliceArgs,
    report: &Path,
) -> Result<(), CliFailure> {
    let mut run = |res: Result<(), ares_core::SliceError>| {
        res.map_err(|error| project_load_failure(error, &mut args.diagnostics, report))
    };
    if !args.saved_transform.ordered().is_empty() {
        run(project.apply_cli_saved_transforms(None, args.saved_transform.ordered()))?;
    }
    if args.repair == Some(true) {
        run(project.repair_volumes())?;
    }
    if args.orient == Some(1) {
        run(project.apply_cli_orientation())?;
    }
    if args.ensure_on_bed == Some(true) {
        project.ensure_import_objects_on_bed();
    }
    Ok(())
}

fn info_text(
    args: &mut DirectSliceArgs,
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
    only_action: bool,
) -> Result<(String, Vec<String>), CliFailure> {
    let output = args.outputdir.clone().unwrap_or_default();
    let report = output.join("result.json");
    if let (Some(project), Some(first_input)) = (admission.project(), args.inputs.first()) {
        warnings.record(first_input, &report, project.substitutions());
    }
    let has_presets = args.load_settings.is_some() || args.load_filaments.is_some();
    let has_mesh = args.inputs.iter().any(|path| {
        matches!(
            crate::input_extension(path).as_deref(),
            Some("stl" | "obj" | "amf")
        )
    });
    let initial_upward = if let Some(project) = admission.project() {
        let source = project
            .upward_source()
            .map_err(|error| slice_err(error, &report))?;
        crate::compatible_machine::export_upward(source, None)?
    } else {
        Vec::new()
    };
    let with_initial_upward =
        |failure: CliFailure| failure.with_upward_report(initial_upward.clone());
    let loaded_presets = if has_presets {
        let presets = if has_mesh {
            ExportPresets::load_stl(args, &report, Some(warnings)).map_err(with_initial_upward)?
        } else {
            let mut ctx = crate::preset_sources::PresetReadContext::new(
                &report,
                Some(&mut args.diagnostics),
                Some(warnings),
            );
            ExportPresets::load(
                args.datadir.as_deref(),
                args.load_settings.as_deref().unwrap_or_default(),
                args.load_filaments.as_deref().unwrap_or_default(),
                &mut ctx,
            )
            .map_err(with_initial_upward)?
        };
        presets.validate(&report).map_err(with_initial_upward)?;
        Some(presets)
    } else {
        None
    };
    let (models, upward_report) = if admission
        .project()
        .is_some_and(|project| !project.is_plain_3mf())
    {
        let preloaded = admission.take().expect("checked above");
        let settings = loaded_presets
            .as_ref()
            .map(|presets| as_load_settings_files(&presets.settings))
            .unwrap_or_default();
        let filaments = loaded_presets
            .as_ref()
            .map(|presets| as_load_settings_files(&presets.filaments))
            .unwrap_or_default();
        let presets = ares_core::LoadSettingsRequest {
            settings: &settings,
            filaments: &filaments,
            loaded_sources: loaded_presets.as_ref().map(|presets| &presets.sources),
            overrides: &args.print_overrides,
        };
        let refresh_args = crate::native_refresh::SavedProjectRefresh {
            datadir: args.datadir.as_deref(),
            report: &report,
            uptodate: args.uptodate,
            uptodate_settings: args.uptodate_settings.as_deref(),
            uptodate_filaments: args.uptodate_filaments.as_deref(),
            enable_timelapse: args.enable_timelapse,
            skip_modified_gcodes: args.project_actions.skip_modified_gcodes,
        };
        let (refreshed, upward) = crate::native_refresh::refresh_saved_project(
            preloaded,
            &presets,
            &refresh_args,
            &mut args.diagnostics,
        )
        .map_err(with_initial_upward)?;
        let refreshed = refreshed
            .prepare_cli_saved(args.enable_timelapse)
            .map_err(|error| slice_err(error, &report).with_upward_report(upward.clone()))?;
        let models = admission.take_models_with_first(
            Some(ares_core::CliModel::Saved(Box::new(refreshed))),
            &report,
        )?;
        (models, upward)
    } else {
        if only_action && args.inputs.len() == 1 {
            log::presets(args, admission.project(), loaded_presets.as_ref(), &report)?;
        }
        (admission.take_models(&report)?, initial_upward)
    };
    let with_upward = |failure: CliFailure| failure.with_upward_report(upward_report.clone());
    crate::failure::technology_without_presets(args, &report).map_err(with_upward)?;
    if args.selection.is_none() {
        crate::direct_stl::repetitions::admit(args, &report).map_err(with_upward)?;
    }
    args.saved_transform
        .validate_scale(&report)
        .map_err(with_upward)?;
    if let Some(message) = args.saved_transform.take_ground_error() {
        return Err(with_upward(
            crate::direct_stl::ground::parse_failure_logged(
                message,
                &report,
                &mut args.diagnostics,
            ),
        ));
    }
    let input_paths = args.inputs.clone();
    let mut text = String::new();
    for (model, input_path) in models.into_iter().zip(input_paths.iter()).rev() {
        let filename = input_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("input.stl");
        let info_error = |error| {
            info_failure(
                error,
                #[cfg(target_os = "linux")]
                &report,
            )
        };
        match model {
            ares_core::CliModel::Saved(mut project)
            | ares_core::CliModel::Plain(mut project, _) => {
                apply_project_info_transforms(&mut project, args, &report)?;
                for object in project.objects() {
                    text.push_str(&object.print_info_for_source(filename).map_err(info_error)?);
                }
            }
            model @ (ares_core::CliModel::Stl(_)
            | ares_core::CliModel::Obj(..)
            | ares_core::CliModel::Amf(..)) => {
                let loaded = loaded_presets
                    .as_ref()
                    .filter(|_| has_mesh)
                    .map(|presets| (presets, &args.print_overrides));
                let opts = (
                    args.saved_transform.ordered(),
                    args.repair == Some(true),
                    args.orient == Some(1),
                    args.ensure_on_bed == Some(true),
                );
                let mut project = stl_info_project((model, filename), loaded, opts)
                    .map_err(|error| project_load_failure(error, &mut args.diagnostics, &report))?;
                project.add_default_instances();
                for object in project.objects() {
                    text.push_str(&object.print_info_for_source(filename).map_err(info_error)?);
                }
            }
            _ => {
                return Err(CliFailure::invalid_parameters(
                    #[cfg(target_os = "linux")]
                    &report,
                    "--info requires STL or 3MF input\n".to_owned(),
                ));
            }
        }
    }
    Ok((text, upward_report))
}

pub(super) fn print_info_only(
    args: &mut DirectSliceArgs,
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    let (text, _) = info_text(args, warnings, admission, false)?;
    print_text(&text)
}

pub(super) fn run_export_stl_with_info(
    args: &mut DirectSliceArgs,
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    if args.info {
        print_info_only(args, warnings, admission)?;
        args.info = false;
    }
    crate::export_stl::run_direct(args, admission)
}

pub(super) fn run(
    mut args: DirectSliceArgs,
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    #[cfg(target_os = "linux")]
    let pipe = crate::progress_pipe::ProgressPipe::start_project(&args);
    let (text, upward_report) = info_text(&mut args, warnings, admission, true)?;
    #[cfg(target_os = "linux")]
    pipe.loading_finished();
    print_text(&text)?;
    #[cfg(target_os = "linux")]
    {
        let output = args.outputdir.clone().unwrap_or_default();
        let report = output.join("result.json");
        crate::result_json::write_action_result(
            &report,
            (0, "Success."),
            (0, args.strict_enabled()),
            &upward_report,
            &warnings.take(),
        );
        #[cfg(target_os = "linux")]
        pipe.finish_project();
    }
    #[cfg(not(target_os = "linux"))]
    let _ = upward_report;
    Ok(())
}
