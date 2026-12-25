//! `--info` action for direct inputs without a slice/export action:
//! prints each loaded object's `ModelObject::print_info` text
//! (`OrcaSlicer.cpp:6335-6340`, `Model.cpp:2564-2603`) and records success.

mod log;

use std::{fs, io, io::Write, path::Path, sync::Arc};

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
            print_info_only(&mut direct, admission)?;
            direct.info = false;
        } else {
            return run(direct, admission);
        }
    }
    match direct.export_3mf.clone().as_deref() {
        Some(output) => {
            crate::export_3mf::run_direct(&mut direct, output, warnings, admission).await
        }
        None => crate::direct_stl::run(&mut direct, warnings, admission).await,
    }
}

enum ParsedInfoInput {
    Archive {
        filename: String,
        opened: ares_core::CliPresetProject,
    },
    Stl {
        path: std::path::PathBuf,
        filename: String,
        model: Box<ares_core::ImportedStl>,
    },
}

fn info_text(
    args: &mut DirectSliceArgs,
    admission: &mut crate::first_3mf::Admission,
    only_action: bool,
) -> Result<(String, Vec<String>), CliFailure> {
    let output = args.outputdir.clone().unwrap_or_default();
    let report = output.join("result.json");
    let has_presets = args.load_settings.is_some() || args.load_filaments.is_some();
    let input_paths = args.inputs.clone();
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
    let mut parsed = Vec::with_capacity(input_paths.len());
    for (index, input_path) in input_paths.iter().enumerate() {
        let filename = input_path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("input.stl");
        let extension = crate::input_extension(input_path);
        let (preloaded_bytes, preloaded_project) =
            if index == 0 && extension.as_deref() == Some("3mf") {
                admission.take_with_bytes()
            } else {
                (None, None)
            };
        let input_arc = match preloaded_bytes {
            Some(bytes) => bytes,
            None => Arc::new(fs::read(input_path).map_err(|error| {
                if error.kind() == io::ErrorKind::NotFound {
                    CliFailure::missing_input(
                        input_path,
                        #[cfg(target_os = "linux")]
                        &output.join("plate_1.gcode"),
                    )
                } else {
                    error.into()
                }
            })?),
        };
        let input = input_arc.as_slice();
        match extension.as_deref() {
            Some("3mf") => {
                let opened = match preloaded_project {
                    Some(project) => project,
                    None => ares_core::CliPresetProject::open_3mf(
                        input_arc.clone(),
                        args.allow_newer_file,
                    )
                    .map_err(load_error)?,
                };
                parsed.push(ParsedInfoInput::Archive {
                    filename: filename.to_owned(),
                    opened,
                });
            }
            Some("stl") => {
                let model =
                    ares_core::ImportedStl::read(input, filename).map_err(|error| match error {
                        ares_core::SliceError::ModelRead(_)
                        | ares_core::SliceError::InvalidInput(_) => {
                            CliFailure::invalid_model_input(
                                input_path,
                                #[cfg(target_os = "linux")]
                                &report,
                            )
                        }
                        error => project_load_failure(error, &mut args.diagnostics, &report),
                    })?;
                parsed.push(ParsedInfoInput::Stl {
                    path: input_path.clone(),
                    filename: filename.to_owned(),
                    model: Box::new(model),
                });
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
    let has_stl = parsed
        .iter()
        .any(|item| matches!(item, ParsedInfoInput::Stl { .. }));
    let presets = if has_presets {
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
        Some(presets)
    } else {
        None
    };
    if only_action && let [item] = parsed.as_slice() {
        log::presets(args, item, presets.as_ref(), &report)?;
    }
    let loaded = presets
        .filter(|_| has_stl)
        .map(|presets| (presets, args.print_overrides.clone()));
    let mut text = String::new();
    let mut upward_report = Vec::new();
    for item in parsed.into_iter().rev() {
        let mut item_text = String::new();
        let mut item_upward = None;
        match item {
            ParsedInfoInput::Archive {
                filename,
                mut opened,
            } => {
                let source = opened.upward_source().map_err(load_error)?;
                item_upward = Some(crate::compatible_machine::export_upward(source, None)?);
                let transforms = args.saved_transform.ordered();
                if !transforms.is_empty() {
                    opened
                        .project_mut()
                        .unwrap()
                        .apply_cli_saved_transforms(None, transforms)
                        .map_err(load_error)?;
                }
                for object in opened.project().unwrap().objects() {
                    item_text.push_str(
                        &object
                            .print_info_for_source(&filename)
                            .map_err(info_error)?,
                    );
                }
            }
            ParsedInfoInput::Stl {
                path,
                filename,
                model,
            } => {
                let options = match loaded.as_ref() {
                    Some((presets, _)) => ares_core::CliInspectOptions {
                        loaded_sources: Some(&presets.sources),
                        ..Default::default()
                    },
                    None => ares_core::CliInspectOptions::default(),
                };
                let mut project = match loaded.as_ref() {
                    Some((presets, overrides)) => {
                        let settings = as_load_settings_files(&presets.settings);
                        let filaments = as_load_settings_files(&presets.filaments);
                        ares_core::load_cli_inspect_project_from_models(
                            vec![ares_core::CliModel::Stl(model)],
                            &[&filename],
                            (&settings, &filaments),
                            overrides,
                            options,
                        )
                    }
                    None => ares_core::load_cli_inspect_project_from_models(
                        vec![ares_core::CliModel::Stl(model)],
                        &[&filename],
                        (&[], &[]),
                        &Default::default(),
                        options,
                    ),
                }
                .map_err(|error| match error {
                    ares_core::SliceError::ModelRead(_)
                    | ares_core::SliceError::InvalidInput(_) => CliFailure::invalid_model_input(
                        &path,
                        #[cfg(target_os = "linux")]
                        &report,
                    ),
                    error => project_load_failure(error, &mut args.diagnostics, &report),
                })?;
                project.add_default_instances();
                item_text.push_str(&project.print_info_text().map_err(info_error)?);
            }
        }
        if let Some(item_upward) = item_upward {
            upward_report = item_upward;
        }
        text.push_str(&item_text);
    }
    crate::failure::technology_without_presets(args, &report)?;
    Ok((text, upward_report))
}

pub(super) fn print_info_only(
    args: &mut DirectSliceArgs,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    let (text, _) = info_text(args, admission, false)?;
    print_text(&text)
}

pub(super) fn run_export_stl_with_info(
    args: &mut DirectSliceArgs,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    if args.info {
        print_info_only(args, admission)?;
        args.info = false;
    }
    crate::export_stl::run_direct(args, admission)
}

pub(super) fn run(
    mut args: DirectSliceArgs,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    #[cfg(target_os = "linux")]
    let pipe = crate::progress_pipe::ProgressPipe::start_project(&args);
    let (text, upward_report) = info_text(&mut args, admission, true)?;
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
