//! `--info` action for direct inputs without a slice/export action:
//! prints each loaded object's `ModelObject::print_info` text
//! (`OrcaSlicer.cpp:6335-6340`, `Model.cpp:2564-2603`) and records success.

use std::{collections::BTreeMap, io, io::Write, path::Path};

use ares_core::{CliModel, SliceError};

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slice_error_to_failure},
    preset_sources::{ExportPresets, as_load_settings_files},
};

mod presets;
use presets::log_standalone_vendors;

pub(super) fn info_failure(
    error: SliceError,
    #[cfg(target_os = "linux")] output: &Path,
) -> CliFailure {
    CliFailure::invalid_parameters(
        #[cfg(target_os = "linux")]
        output,
        format!("{error}\n"),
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
    admission.record_warnings(&report, warnings);
    let has_presets = args.load_settings.is_some() || args.load_filaments.is_some();
    let standalone = args.selection.is_none() && args.export_3mf.is_none();
    if standalone && !has_presets {
        if let Some(project) = admission.project() {
            let source = project.upward_source().map_err(|error| {
                slice_error_to_failure(
                    error,
                    &report,
                    #[cfg(target_os = "linux")]
                    0,
                )
            })?;
            log_standalone_vendors(
                args,
                source,
                #[cfg(target_os = "linux")]
                &report,
            )?;
        } else if args.uptodate {
            args.diagnostics.uptodate_missing_variants(true, true);
        }
    }
    let initial_upward = crate::compatible_machine::admitted_upward(admission)?;
    let with_initial = |failure: CliFailure| failure.with_upward_report(initial_upward.clone());
    let presets =
        crate::inspect_load::load_optional_presets_with_warnings(args, &report, Some(warnings))
            .map_err(with_initial)?;
    let (mut models, upward_report) = if admission
        .project()
        .is_some_and(|project| !project.is_plain_3mf())
    {
        let preloaded = admission.take().expect("checked above");
        let settings = presets
            .as_ref()
            .map(|p| as_load_settings_files(&p.settings))
            .unwrap_or_default();
        let filaments = presets
            .as_ref()
            .map(|p| as_load_settings_files(&p.filaments))
            .unwrap_or_default();
        let request = ares_core::LoadSettingsRequest {
            settings: &settings,
            filaments: &filaments,
            loaded_sources: presets.as_ref().map(|p| &p.sources),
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
            &request,
            &refresh_args,
            &mut args.diagnostics,
        )
        .map_err(with_initial)?;
        let refreshed = refreshed
            .prepare_cli_saved(args.enable_timelapse)
            .map_err(|error| {
                slice_error_to_failure(
                    error,
                    &report,
                    #[cfg(target_os = "linux")]
                    0,
                )
                .with_upward_report(upward.clone())
            })?;
        let models = admission.take_models_with_first(
            Some(CliModel::Saved(Box::new(refreshed))),
            args,
            &report,
            presets.as_ref(),
        )?;
        (models, upward)
    } else {
        (
            admission.take_models(args, &report, presets.as_ref())?,
            initial_upward,
        )
    };
    let with_upward = |failure: CliFailure| failure.with_upward_report(upward_report.clone());
    if let Some(CliModel::Saved(project)) = models.first_mut() {
        project.validate_loaded_config().map_err(|error| {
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
    }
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
    let all_stl = !args.inputs.is_empty()
        && args
            .inputs
            .iter()
            .all(|path| crate::input_extension(path).as_deref() == Some("stl"));
    let single_obj_or_amf = matches!(
        args.inputs.as_slice(),
        [path] if matches!(crate::input_extension(path).as_deref(), Some("obj" | "amf"))
    );
    let merge_inspect = all_stl
        || single_obj_or_amf
        || (args.assemble
            && args.inputs.len() > 1
            && args.inputs.iter().all(|path| {
                matches!(
                    crate::input_extension(path).as_deref(),
                    Some("stl" | "3mf" | "obj")
                )
            }));
    if merge_inspect {
        let (mut project, _) = match presets.as_ref() {
            Some(presets) => crate::inspect_load::load_models_with(args, &report, models, presets)?,
            None => crate::inspect_load::load_models(args, &output, models)?,
        };
        if standalone && let Some((old, new)) = project.take_pending_bed_reduction() {
            args.diagnostics.bed_reduction(old, new);
        }
        project.add_default_instances();
        let single_source = single_obj_or_amf.then(|| {
            args.inputs[0]
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("input.stl")
        });
        let text = merged_info_text(&project, single_source, &report)?;
        crate::failure::technology_without_presets(args, &report)?;
        crate::direct_stl::repetitions::admit(args, &report)?;
        return Ok((text, upward_report));
    }
    let mut infos = Vec::new();
    for (model, input_path) in models.iter().zip(&args.inputs) {
        let filename = input_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("input.stl");
        let source = if args
            .saved_transform
            .ordered()
            .iter()
            .any(|transform| matches!(transform, ares_core::CliSavedProjectTransform::Assemble))
        {
            ""
        } else {
            filename
        };
        infos.extend(object_infos(model, source, args).map_err(|error| {
            if matches!(error, SliceError::GroundFacePointMiss) {
                return crate::direct_stl::ground::point_miss_failure(
                    &report,
                    Some(&mut args.diagnostics),
                );
            }
            info_failure(
                error,
                #[cfg(target_os = "linux")]
                &report,
            )
        })?);
    }
    crate::failure::technology_without_presets(args, &report)?;
    crate::direct_stl::repetitions::admit(args, &report)?;
    let text = arranged_text(args, &output, presets.as_ref(), (models, infos))?;
    Ok((text, upward_report))
}

fn merged_info_text(
    project: &ares_core::Project,
    single_source: Option<&str>,
    #[cfg(target_os = "linux")] report: &Path,
    #[cfg(not(target_os = "linux"))] _report: &Path,
) -> Result<String, CliFailure> {
    let map_err = |error| {
        info_failure(
            error,
            #[cfg(target_os = "linux")]
            report,
        )
    };
    let Some(filename) = single_source else {
        return project.print_info_text().map_err(map_err);
    };
    let mut out = String::new();
    for object in project.objects() {
        out.push_str(&object.print_info_for_source(filename).map_err(map_err)?);
    }
    Ok(out)
}

/// The info texts of one file's objects after the transforms given for a 3MF.
fn object_infos(
    model: &CliModel,
    filename: &str,
    args: &DirectSliceArgs,
) -> Result<Vec<String>, SliceError> {
    let transforms = args.saved_transform.ordered();
    let repair = args.repair == Some(true);
    let orient = args.effective_orient();
    let ensure_on_bed = args.ensure_on_bed == Some(true);
    let (CliModel::Saved(project) | CliModel::Plain(project, _)) = model else {
        return model.object_infos(filename);
    };
    if transforms.is_empty() && !repair && !orient && !ensure_on_bed {
        return model.object_infos(filename);
    }
    let mut project = project.clone();
    if !transforms.is_empty() {
        project.apply_cli_saved_transforms(None, transforms)?;
    }
    if repair {
        project.repair_volumes()?;
    }
    if orient {
        project.apply_cli_orientation()?;
    }
    if ensure_on_bed {
        project.ensure_import_objects_on_bed();
    }
    CliModel::Saved(project).object_infos(filename)
}

/// The info text of every object, in the order the action finds them.
pub(super) fn arranged_text(
    args: &mut DirectSliceArgs,
    output: &Path,
    presets: Option<&ExportPresets>,
    (mut models, infos): (Vec<CliModel>, Vec<String>),
) -> Result<String, CliFailure> {
    if infos.len() < 2 && presets.is_none() {
        if let Some(CliModel::Saved(project)) = models.first_mut()
            && let Some((old, new)) = project.take_pending_bed_reduction()
        {
            args.diagnostics.bed_reduction(old, new);
        }
        return Ok(infos.concat());
    }
    // A single saved project keeps its object ids; merged objects are numbered from 1.
    let ids: Vec<u32> = match models.as_slice() {
        [CliModel::Saved(project)] => project.objects().iter().map(|object| object.id()).collect(),
        _ => (1..=infos.len() as u32).collect(),
    };
    let infos: BTreeMap<u32, String> = ids.into_iter().zip(infos).collect();
    // PartPlate.cpp:8381 leaves the merged objects in arrange order before the action runs.
    let (project, _) = match presets {
        // OrcaSlicer.cpp:2418-3003 checks the loaded presets before any action.
        Some(presets) => crate::inspect_load::load_models_with(
            args,
            &output.join("result.json"),
            models,
            presets,
        )?,
        None => crate::inspect_load::load_models(args, output, models)?,
    };
    Ok(project
        .objects()
        .iter()
        .map(|object| infos[&object.id()].as_str())
        .collect())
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
