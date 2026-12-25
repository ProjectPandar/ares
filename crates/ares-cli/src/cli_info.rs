//! `--info` action for direct inputs without a slice/export action:
//! prints each loaded object's `ModelObject::print_info` text
//! (`OrcaSlicer.cpp:6335-6340`, `Model.cpp:2564-2603`) and records success.

use std::{io, io::Write, path::Path};

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, is_preset_stage_error, preset_stage_failure, slice_error_to_failure},
    preset_sources::{ExportPresets, as_load_settings_files},
};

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
        #[cfg(target_os = "linux")]
        crate::result_json::write_action_result(
            &direct
                .outputdir
                .clone()
                .unwrap_or_default()
                .join("result.json"),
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
        return run_export_stl_with_info(&mut direct, admission);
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
            let (text, _) = info_text(&mut direct, admission, &|_| {})?;
            direct.info = false;
            let result = run_action(direct, warnings, admission).await;
            print_text(&text)?;
            return result;
        } else {
            return run(direct, admission);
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
    admission: &mut crate::first_3mf::Admission,
    orient: ares_core::OrientationDiagnostic<'_>,
) -> Result<(String, Vec<String>), CliFailure> {
    let output = args.outputdir.clone().unwrap_or_default();
    let report = output.join("result.json");
    if args.orient == Some(1) && crate::direct_stl::info::all_stl(args) {
        let text = crate::direct_stl::info::oriented_text(args, orient)?;
        crate::failure::technology_without_presets(args, &report)?;
        return Ok((text, Vec::new()));
    }
    let has_presets = args.load_settings.is_some() || args.load_filaments.is_some();
    let has_stl = args
        .inputs
        .iter()
        .any(|path| crate::input_extension(path).as_deref() == Some("stl"));
    let loaded = if has_presets {
        let presets = if has_stl {
            ExportPresets::load_stl(args, &report, None)?
        } else {
            let mut ctx = crate::preset_sources::PresetReadContext::new(
                &report,
                Some(&mut args.diagnostics),
                None,
            );
            ExportPresets::load(
                args.datadir.as_deref(),
                args.load_settings.as_deref().unwrap_or_default(),
                args.load_filaments.as_deref().unwrap_or_default(),
                &mut ctx,
            )?
        };
        presets.validate(&report)?;
        has_stl.then(|| (presets, args.print_overrides.clone()))
    } else {
        None
    };
    let upward_report = if let Some(project) = admission.project() {
        let source = project.upward_source().map_err(|error| {
            slice_error_to_failure(
                error,
                &report,
                #[cfg(target_os = "linux")]
                0,
            )
        })?;
        crate::compatible_machine::export_upward(source, None)?
    } else {
        Vec::new()
    };
    let models = admission.take_models(&report)?;
    let input_paths = args.inputs.clone();
    let mut text = String::new();
    for (model, input_path) in models.into_iter().zip(input_paths.iter()).rev() {
        let filename = input_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("input.stl");
        let load_error = |error| {
            slice_error_to_failure(
                error,
                &report,
                #[cfg(target_os = "linux")]
                0,
            )
        };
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
                let transforms = args.saved_transform.ordered();
                if !transforms.is_empty() {
                    project
                        .apply_cli_saved_transforms(None, transforms)
                        .map_err(load_error)?;
                }
                let oriented = (args.orient == Some(1))
                    .then(|| crate::inspect_load::load_oriented(args, orient))
                    .transpose()?;
                for object in oriented.as_ref().unwrap_or(&project).objects() {
                    text.push_str(&object.print_info_for_source(filename).map_err(info_error)?);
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
                    "--info requires STL or 3MF input\n".to_owned(),
                ));
            }
        }
    }
    crate::failure::technology_without_presets(args, &report)?;
    Ok((text, upward_report))
}

pub(super) fn run_export_stl_with_info(
    args: &mut DirectSliceArgs,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    if args.info {
        let (text, _) = info_text(args, admission, &|_| {})?;
        args.info = false;
        let result = crate::export_stl::run_direct(args, admission);
        print_text(&text)?;
        return result;
    }
    crate::export_stl::run_direct(args, admission)
}

pub(super) fn run(
    mut args: DirectSliceArgs,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    #[cfg(target_os = "linux")]
    let pipe = crate::progress_pipe::ProgressPipe::start_project(&args);
    let (text, upward_report) = info_text(&mut args, admission, &crate::orientation::print)?;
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
            &[],
        );
        #[cfg(target_os = "linux")]
        pipe.finish_project();
    }
    #[cfg(not(target_os = "linux"))]
    let _ = upward_report;
    Ok(())
}
