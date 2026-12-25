//! `--info` action for direct inputs without a slice/export action:
//! prints each loaded object's `ModelObject::print_info` text
//! (`OrcaSlicer.cpp:6335-6340`, `Model.cpp:2564-2603`) and records success.

use std::{io, io::Write, path::Path};

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, is_preset_stage_error, preset_stage_failure, slice_error_to_failure},
    preset_sources::{ExportPresets, as_load_settings_files},
};

mod presets;
use presets::{inspect_saved_with_presets, log_standalone_vendors};

pub(super) fn info_failure(
    error: ares_core::SliceError,
    #[cfg(target_os = "linux")] output: &Path,
) -> CliFailure {
    CliFailure::invalid_parameters(
        #[cfg(target_os = "linux")]
        output,
        format!("{error}\n"),
    )
}

fn project_load_failure(
    error: ares_core::SliceError,
    diagnostics: &mut crate::diagnostics::DiagnosticLog,
    report: &Path,
) -> CliFailure {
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
    loaded: Option<&(ExportPresets, ares_core::ConfigOverrides)>,
) -> Result<ares_core::Project, ares_core::SliceError> {
    let Some((presets, overrides)) = loaded else {
        return ares_core::load_cli_inspect_project_from_models(
            vec![model],
            &[filename],
            (&[], &[]),
            &ares_core::ConfigOverrides::default(),
            ares_core::CliInspectOptions::default(),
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
            ..Default::default()
        },
    )
}

pub(super) fn print_text(text: &str) -> Result<(), CliFailure> {
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    stdout.write_all(text.as_bytes())?;
    stdout.flush()?;
    Ok(())
}

fn info_text(
    args: &mut DirectSliceArgs,
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(String, Vec<String>), CliFailure> {
    let output = args.outputdir.clone().unwrap_or_default();
    let report = output.join("result.json");
    if let (Some(project), Some(first_input)) = (admission.project(), args.inputs.first()) {
        warnings.record(first_input, &report, project.substitutions());
    }
    let has_presets = args.load_settings.is_some() || args.load_filaments.is_some();
    let has_stl = args
        .inputs
        .iter()
        .any(|path| crate::input_extension(path).as_deref() == Some("stl"));
    let standalone = args.selection.is_none() && args.export_3mf.is_none();
    let upward_report = if let Some(project) = admission.project() {
        let source = project.upward_source().map_err(|error| {
            slice_error_to_failure(
                error,
                &report,
                #[cfg(target_os = "linux")]
                0,
            )
        })?;
        if standalone && !has_presets {
            log_standalone_vendors(
                args,
                source,
                #[cfg(target_os = "linux")]
                &report,
            )?;
        }
        crate::compatible_machine::export_upward(source, None)?
    } else {
        if standalone && !has_presets && args.uptodate {
            args.diagnostics.uptodate_missing_variants(true, true);
        }
        Vec::new()
    };
    let with_upward = |failure: CliFailure| failure.with_upward_report(upward_report.clone());
    let presets = if has_presets {
        let presets = if has_stl {
            ExportPresets::load_stl(args, &report, Some(warnings)).map_err(with_upward)?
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
            .map_err(with_upward)?
        };
        presets.validate(&report).map_err(with_upward)?;
        Some(presets)
    } else {
        None
    };
    let validated_first = if admission
        .project()
        .is_some_and(|project| !project.is_plain_3mf())
    {
        let opened = admission.take().expect("checked saved 3MF");
        let source = opened.upward_source().map_err(|error| {
            with_upward(slice_error_to_failure(
                error,
                &report,
                #[cfg(target_os = "linux")]
                0,
            ))
        })?;
        let validated = if let Some(presets) = presets.as_ref() {
            let settings = as_load_settings_files(&presets.settings);
            let filaments = as_load_settings_files(&presets.filaments);
            let request = presets.request(&settings, &filaments, &args.print_overrides);
            opened.validate_project_with_load_settings(&request, false, &args.print_overrides)
        } else {
            let request = ares_core::LoadSettingsRequest {
                loaded_sources: None,
                settings: &[],
                filaments: &[],
                overrides: &args.print_overrides,
            };
            let mut log = std::mem::replace(
                &mut args.diagnostics,
                crate::diagnostics::DiagnosticLog::silent(),
            );
            let saved = crate::settings_export::saved_export(args, &report, &args.print_overrides);
            let flags = (saved.uptodate, saved.actions.skip_modified_gcodes);
            let loaded_refresh = crate::native_refresh::load_for_saved_export(
                &saved,
                source,
                &request,
                Some(&mut log),
            );
            args.diagnostics = log;
            let (refresh, catalog) = loaded_refresh.map_err(with_upward)?;
            opened.validate_project_with_refresh(
                (&request, &args.print_overrides),
                refresh.as_ref(),
                catalog.as_ref(),
                flags,
            )
        };
        let mut project = validated.map_err(|error| {
            crate::preset_sources::log_preset_option_failure(&error, Some(&mut args.diagnostics));
            with_upward(slice_error_to_failure(
                error,
                &report,
                #[cfg(target_os = "linux")]
                0,
            ))
        })?;
        if standalone && let Some((old, new)) = project.take_pending_bed_reduction() {
            args.diagnostics.bed_reduction(old, new);
        }
        Some(ares_core::CliModel::Saved(Box::new(project)))
    } else {
        None
    };
    let loaded = presets.map(|presets| (presets, args.print_overrides.clone()));
    let models = admission.take_models_with_first(validated_first, &report)?;
    let input_paths = args.inputs.clone();
    let info_error = |error| {
        info_failure(
            error,
            #[cfg(target_os = "linux")]
            &report,
        )
    };
    let mut text = String::new();
    let merge_inspect = !input_paths.is_empty()
        && (input_paths
            .iter()
            .all(|path| crate::input_extension(path).as_deref() == Some("stl"))
            || (args.assemble
                && input_paths.len() > 1
                && input_paths.iter().all(|path| {
                    matches!(
                        crate::input_extension(path).as_deref(),
                        Some("stl" | "3mf" | "obj")
                    )
                })));
    if merge_inspect {
        let filenames: Vec<&str> = input_paths
            .iter()
            .map(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("input.stl")
            })
            .collect();
        let settings = loaded
            .as_ref()
            .map(|(presets, _)| as_load_settings_files(&presets.settings))
            .unwrap_or_default();
        let filaments = loaded
            .as_ref()
            .map(|(presets, _)| as_load_settings_files(&presets.filaments))
            .unwrap_or_default();
        let overrides = loaded
            .as_ref()
            .map_or(&args.print_overrides, |(_, overrides)| overrides);
        let options = ares_core::CliInspectOptions {
            loaded_sources: loaded.as_ref().map(|(presets, _)| &presets.sources),
            transforms: args.saved_transform.ordered(),
            arrange: args.arrange.requested().then(|| args.arrange.core_mode()),
            allow_rotations: args.arrange.allow_rotations,
            align_to_y_axis: args.arrange.align_to_y_axis,
            orient: args.effective_orient(),
            ensure_on_bed: args.ensure_on_bed == Some(true),
            repair: args.repair == Some(true),
            preloaded: None,
            clone_objects: &args.clone_objects,
            load_filament_ids: &args.load_filament_ids,
        };
        let mut project = ares_core::load_cli_inspect_project_from_models(
            models,
            &filenames,
            (&settings, &filaments),
            overrides,
            options,
        )
        .map_err(|error| project_load_failure(error, &mut args.diagnostics, &report))?;
        if standalone && let Some((old, new)) = project.take_pending_bed_reduction() {
            args.diagnostics.bed_reduction(old, new);
        }
        project.add_default_instances();
        text.push_str(&project.print_info_text().map_err(info_error)?);
        crate::failure::technology_without_presets(args, &report)?;
        return Ok((text, upward_report));
    }
    for (model, input_path) in models.into_iter().zip(input_paths.iter()) {
        let filename = input_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("input.stl");
        let load_error = |error| {
            with_upward(slice_error_to_failure(
                error,
                &report,
                #[cfg(target_os = "linux")]
                0,
            ))
        };
        match model {
            ares_core::CliModel::Saved(mut project) => {
                if let Some(loaded) = loaded.as_ref() {
                    project = inspect_saved_with_presets(
                        project,
                        filename,
                        loaded,
                        (args, standalone, &report),
                    )?;
                } else if !args.saved_transform.ordered().is_empty() {
                    project
                        .apply_cli_saved_transforms(None, args.saved_transform.ordered())
                        .map_err(load_error)?;
                }
                let source = if args.saved_transform.ordered().iter().any(|transform| {
                    matches!(transform, ares_core::CliSavedProjectTransform::Assemble)
                }) {
                    ""
                } else {
                    filename
                };
                for object in project.objects() {
                    text.push_str(&object.print_info_for_source(source).map_err(info_error)?);
                }
            }
            ares_core::CliModel::Plain(mut project, _) => {
                let transforms = args.saved_transform.ordered();
                if !transforms.is_empty() {
                    project
                        .apply_cli_saved_transforms(None, transforms)
                        .map_err(load_error)?;
                }
                let source = if transforms.iter().any(|transform| {
                    matches!(transform, ares_core::CliSavedProjectTransform::Assemble)
                }) {
                    ""
                } else {
                    filename
                };
                for object in project.objects() {
                    text.push_str(&object.print_info_for_source(source).map_err(info_error)?);
                }
            }
            model @ ares_core::CliModel::Stl(_) => {
                let mut project = stl_info_project((model, filename), loaded.as_ref())
                    .map_err(|error| project_load_failure(error, &mut args.diagnostics, &report))?;
                project.add_default_instances();
                text.push_str(&project.print_info_text().map_err(info_error)?);
            }
            _ => {
                return Err(CliFailure::invalid_parameters(
                    #[cfg(target_os = "linux")]
                    &report,
                    "--info requires STL or 3MF input
"
                    .to_owned(),
                ));
            }
        }
    }
    crate::failure::technology_without_presets(args, &report)?;
    Ok((text, upward_report))
}

pub(super) fn print_info_only(
    args: &mut DirectSliceArgs,
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
) -> Result<Vec<String>, CliFailure> {
    let (text, upward) = info_text(args, warnings, admission)?;
    print_text(&text)?;
    Ok(upward)
}
