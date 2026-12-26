//! `--info` action for direct inputs without a slice/export action:
//! prints each loaded object's `ModelObject::print_info` text
//! (`OrcaSlicer.cpp:6335-6340`, `Model.cpp:2564-2603`) and records success.

use std::{collections::BTreeMap, io, io::Write, path::Path};

use ares_core::{CliModel, SliceError};

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slice_error_to_failure},
    preset_sources::ExportPresets,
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
            // The export prints the orientations itself.
            let (text, _) = info_text(&mut direct, warnings, admission, &|_| {})?;
            warnings.seal();
            direct.info = false;
            let result = run_action(direct, warnings, admission).await;
            print_text(&text)?;
            return result;
        } else {
            return run(direct, warnings, admission);
        }
    }
    run_action(direct, warnings, admission).await
}

async fn run_action(
    mut direct: DirectSliceArgs,
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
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
    orient: ares_core::OrientationDiagnostic<'_>,
) -> Result<(String, Vec<String>), CliFailure> {
    let output = args.outputdir.clone().unwrap_or_default();
    let report = output.join("result.json");
    admission.record_warnings(&report, warnings);
    let upward_report = crate::compatible_machine::admitted_upward(admission)?;
    if args.orient == Some(1) && crate::direct_stl::info::all_stl(args) {
        let text = crate::direct_stl::info::oriented_text(args, orient)?;
        crate::failure::technology_without_presets(args, &report)?;
        crate::direct_stl::repetitions::admit(args, &report)?;
        return Ok((text, upward_report));
    }
    let with_upward = |failure: CliFailure| failure.with_upward_report(upward_report.clone());
    let presets =
        crate::inspect_load::load_optional_presets_with_warnings(args, &report, Some(warnings))?;
    let models = admission.take_models(args, &report, presets.as_ref())?;
    if let Some(CliModel::Saved(project)) = models.first() {
        project.validate_loaded_config().map_err(|error| {
            crate::preset_sources::log_preset_option_failure(&error, Some(&mut args.diagnostics));
            with_upward(slice_error_to_failure(
                error,
                &report,
                #[cfg(target_os = "linux")]
                0,
            ))
        })?;
    }
    let filenames: Vec<String> = args
        .inputs
        .iter()
        .map(|input_path| {
            input_path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("input.stl")
                .to_owned()
        })
        .collect();
    let mut infos = Vec::new();
    for (model, filename) in models.iter().zip(&filenames) {
        infos.extend(object_infos(model, filename, args, orient, &report)?);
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
    args: &mut DirectSliceArgs,
    orient: ares_core::OrientationDiagnostic<'_>,
    report: &Path,
) -> Result<Vec<String>, CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = report;
    let info_err = |error| {
        info_failure(
            error,
            #[cfg(target_os = "linux")]
            report,
        )
    };
    let (CliModel::Saved(project) | CliModel::Plain(project, _)) = model else {
        return model.object_infos(filename).map_err(info_err);
    };
    if args.orient == Some(1) {
        let oriented = crate::inspect_load::load_oriented(args, orient)?;
        return oriented
            .objects()
            .iter()
            .map(|object| object.print_info_for_source(filename).map_err(info_err))
            .collect();
    }
    let transforms = args.saved_transform.ordered();
    if transforms.is_empty() {
        return model.object_infos(filename).map_err(info_err);
    }
    let mut project = project.clone();
    project
        .apply_cli_saved_transforms(None, transforms)
        .map_err(info_err)?;
    CliModel::Saved(project)
        .object_infos(filename)
        .map_err(info_err)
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
            None,
        )?,
        None => crate::inspect_load::load_models(args, output, models)?,
    };
    Ok(project
        .objects()
        .iter()
        .map(|object| infos[&object.id()].as_str())
        .collect())
}

pub(super) fn run_export_stl_with_info(
    args: &mut DirectSliceArgs,
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    let deferred_info = if args.info {
        let (text, _) = info_text(args, warnings, admission, &|_| {})?;
        warnings.seal();
        args.info = false;
        Some(text)
    } else {
        None
    };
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
    let result = crate::export_stl::run_direct(args, warnings, admission);
    if let Some(text) = deferred_info {
        print_text(&text)?;
    }
    result
}

pub(super) fn run(
    mut args: DirectSliceArgs,
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    #[cfg(target_os = "linux")]
    let pipe = crate::progress_pipe::ProgressPipe::start_project(&args);
    let (text, upward_report) =
        info_text(&mut args, warnings, admission, &crate::orientation::print)?;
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
