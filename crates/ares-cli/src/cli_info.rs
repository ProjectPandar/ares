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

fn export_settings_stdout_conflict(args: &DirectSliceArgs) -> Option<CliFailure> {
    if args.export_settings.as_deref() != Some(Path::new("-")) {
        return None;
    }
    Some(CliFailure::invalid_parameters(
        #[cfg(target_os = "linux")]
        &args
            .outputdir
            .clone()
            .unwrap_or_default()
            .join("result.json"),
        "--export-settings - cannot be combined with --info\n".to_owned(),
    ))
}

pub(super) async fn dispatch_none(
    mut direct: DirectSliceArgs,
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    if direct.help && direct.help_only() {
        let report = direct
            .outputdir
            .clone()
            .unwrap_or_default()
            .join("result.json");
        crate::direct_stl::repetitions::admit(&mut direct, &report)?;
        #[cfg(target_os = "linux")]
        crate::result_json::write_action_result(
            &report,
            (0, "Success."),
            (0, direct.strict_enabled()),
            &[],
            &[],
        );
        return Ok(());
    }
    if direct.info
        && let Some(failure) = export_settings_stdout_conflict(&direct)
    {
        return Err(failure);
    }
    if direct.assemble || direct.load_assemble_list.is_some() {
        let mut diagnostics = std::mem::replace(
            &mut direct.diagnostics,
            crate::diagnostics::DiagnosticLog::silent(),
        );
        let args = direct.into_slice_args();
        return crate::assembly::slice(&args, &mut diagnostics).await;
    }
    if direct.export_stl {
        return run_export_stl_with_info(&mut direct, warnings, admission);
    }
    if direct.inspect_mesh.is_some() {
        return crate::mesh_inspect::run(direct, admission);
    }
    if direct.info && direct.selection.is_none() {
        if direct.export_3mf.is_some()
            || direct.export_settings.is_some()
            || direct.export_stls.is_some()
        {
            print_info_only(&mut direct, warnings, admission)?;
            warnings.seal();
            direct.info = false;
        } else {
            return run(direct, warnings, admission);
        }
    }
    match direct.export_3mf.clone().as_deref() {
        Some(output) => {
            crate::export_3mf::run_direct(&mut direct, output, warnings, admission).await
        }
        None => crate::direct_stl::run(&mut direct, warnings, admission).await,
    }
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
    let upward_report = crate::compatible_machine::admitted_upward(admission)?;
    let has_stl = args
        .inputs
        .iter()
        .any(|path| crate::input_extension(path).as_deref() == Some("stl"));
    let with_upward = |failure: CliFailure| failure.with_upward_report(upward_report.clone());
    let presets = if !has_presets {
        None
    } else {
        let presets = if has_stl {
            ExportPresets::load_stl(args, &report, Some(warnings)).map_err(with_upward)?
        } else {
            let mut ctx = crate::preset_sources::PresetReadContext::new(
                args.datadir.as_deref(),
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
                (source, opened.is_bbl_family_3mf() && args.inputs.len() == 1),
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
        let project = validated.map_err(|error| {
            crate::preset_sources::log_preset_option_failure(&error, Some(&mut args.diagnostics));
            with_upward(slice_error_to_failure(
                error,
                &report,
                #[cfg(target_os = "linux")]
                0,
            ))
        })?;
        Some(ares_core::CliModel::Saved(Box::new(project)))
    } else {
        None
    };
    let models =
        admission.take_models_with_first(validated_first, args, &report, presets.as_ref())?;
    let mut infos = Vec::new();
    for (model, input_path) in models.iter().zip(&args.inputs) {
        let filename = input_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("input.stl");
        infos.extend(object_infos(model, filename, args).map_err(|error| {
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

/// The info texts of one file's objects after the transforms given for a 3MF.
fn object_infos(
    model: &CliModel,
    filename: &str,
    args: &DirectSliceArgs,
) -> Result<Vec<String>, SliceError> {
    let transforms = args.saved_transform.ordered();
    let (CliModel::Saved(project) | CliModel::Plain(project, _)) = model else {
        return model.object_infos(filename);
    };
    if transforms.is_empty() {
        return model.object_infos(filename);
    }
    let mut project = project.clone();
    project.apply_cli_saved_transforms(None, transforms)?;
    CliModel::Saved(project).object_infos(filename)
}

/// The info text of every object, in the order the action finds them.
pub(super) fn arranged_text(
    args: &mut DirectSliceArgs,
    output: &Path,
    presets: Option<&ExportPresets>,
    (models, infos): (Vec<CliModel>, Vec<String>),
) -> Result<String, CliFailure> {
    if infos.len() < 2 && presets.is_none() {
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
) -> Result<(), CliFailure> {
    let (text, _) = info_text(args, warnings, admission)?;
    print_text(&text)
}

pub(super) fn run_export_stl_with_info(
    args: &mut DirectSliceArgs,
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    if args.info {
        print_info_only(args, warnings, admission)?;
        warnings.seal();
        args.info = false;
    }
    if let Some(destination) = args.export_settings.clone() {
        let input = args.inputs[0].clone();
        let overrides = crate::preset_sources::take_cli_config_overrides(args)?;
        crate::settings_export::run(
            (&input, &destination),
            args,
            &overrides,
            warnings,
            admission,
        )?;
    }
    crate::export_stl::run_direct(args, warnings, admission)
}

pub(super) fn run(
    mut args: DirectSliceArgs,
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    #[cfg(target_os = "linux")]
    let pipe = crate::progress_pipe::ProgressPipe::start_project(&args);
    let (text, upward_report) = info_text(&mut args, warnings, admission)?;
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
