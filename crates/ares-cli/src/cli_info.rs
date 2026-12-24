//! `--info` action for direct inputs without a slice/export action:
//! prints each loaded object's `ModelObject::print_info` text
//! (`OrcaSlicer.cpp:6335-6340`, `Model.cpp:2564-2603`) and records success.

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

fn read_stl_input(path: &std::path::Path, output: &std::path::Path) -> Result<Vec<u8>, CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    match fs::read(path) {
        Ok(bytes) => Ok(bytes),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Err(CliFailure::missing_input(
            path,
            #[cfg(target_os = "linux")]
            &output.join("plate_1.gcode"),
        )),
        Err(error) => Err(error.into()),
    }
}

fn info_text(
    args: &mut DirectSliceArgs,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(String, Vec<String>), CliFailure> {
    let output = args.outputdir.clone().unwrap_or_default();
    let report = output.join("result.json");
    let has_presets = args.load_settings.is_some() || args.load_filaments.is_some();
    let mut loaded = None;
    let mut text = String::new();
    let mut upward_report = Vec::new();
    let input_paths = args.inputs.clone();
    if !input_paths.is_empty()
        && input_paths
            .iter()
            .all(|path| crate::input_extension(path).as_deref() == Some("stl"))
    {
        let mut inputs_bytes = Vec::with_capacity(input_paths.len());
        let mut names = Vec::with_capacity(input_paths.len());
        for path in &input_paths {
            let bytes = read_stl_input(path, &output)?;
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("input.stl")
                .to_owned();
            inputs_bytes.push(bytes);
            names.push(name);
        }
        let inputs: Vec<(&[u8], &str)> = inputs_bytes
            .iter()
            .zip(&names)
            .map(|(bytes, name)| (bytes.as_slice(), name.as_str()))
            .collect();
        let loaded = if has_presets {
            let presets = ExportPresets::load_stl(args, &report)?;
            presets.validate(&report)?;
            Some((presets, args.print_overrides.clone()))
        } else {
            None
        };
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
            orient: args.orient == Some(1),
            ensure_on_bed: args.ensure_on_bed == Some(true),
            repair: args.repair == Some(true),
            preloaded: None,
            clone_objects: &args.clone_objects,
            load_filament_ids: &args.load_filament_ids,
        };
        let mut project = ares_core::load_cli_inspect_project_with_options(
            &inputs, &settings, &filaments, overrides, options,
        )
        .map_err(|error| project_load_failure(error, &mut args.diagnostics, &report))?;
        project.add_default_instances();
        let info_error = |error| {
            info_failure(
                error,
                #[cfg(target_os = "linux")]
                &report,
            )
        };
        let text = project.print_info_text().map_err(info_error)?;
        crate::failure::technology_without_presets(args, &report)?;
        return Ok((text, upward_report));
    }
    let order: Vec<usize> = if args.clone_objects.is_empty() {
        (0..input_paths.len()).rev().collect()
    } else {
        (0..input_paths.len()).collect()
    };
    for index in order {
        let input_path = &input_paths[index];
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
        if extension.as_deref() == Some("stl") && has_presets && loaded.is_none() {
            let presets = ExportPresets::load_stl(args, &report, None)?;
            presets.validate(&report)?;
            let overrides = args.print_overrides.clone();
            loaded = Some((presets, overrides));
        }
        let mut piece = String::new();
        match extension.as_deref() {
            Some("3mf") => {
                let mut opened = match preloaded_project {
                    Some(project) => project,
                    None => ares_core::CliPresetProject::open_3mf(
                        input_arc.clone(),
                        args.allow_newer_file,
                    )
                    .map_err(load_error)?,
                };
                let source = opened.upward_source().map_err(|error| {
                    slice_error_to_failure(
                        error,
                        &report,
                        #[cfg(target_os = "linux")]
                        0,
                    )
                })?;
                upward_report = crate::compatible_machine::export_upward(source, None)?;
                let transforms = args.saved_transform.ordered();
                if !transforms.is_empty() {
                    opened
                        .project_mut()
                        .unwrap()
                        .apply_cli_saved_transforms(None, transforms)
                        .map_err(load_error)?;
                }
                for object in opened.project().unwrap().objects() {
                    piece.push_str(&object.print_info_for_source(filename).map_err(info_error)?);
                }
            }
            Some("stl") => {
                let mut project = match loaded.as_ref() {
                    Some((presets, overrides)) => {
                        let settings = as_load_settings_files(&presets.settings);
                        let filaments = as_load_settings_files(&presets.filaments);
                        ares_core::load_cli_inspect_project_with_overrides(
                            &[(input, filename)],
                            Some(&presets.sources),
                            &settings,
                            &filaments,
                            overrides,
                        )
                    }
                    None => {
                        ares_core::load_cli_inspect_project(&[(input, filename)], None, &[], &[])
                    }
                }
                .map_err(|error| project_load_failure(error, &mut args.diagnostics, &report))?;
                project.add_default_instances();
                piece.push_str(&project.print_info_text().map_err(info_error)?);
            }
            _ => {
                return Err(CliFailure::invalid_parameters(
                    #[cfg(target_os = "linux")]
                    &report,
                    "--info requires STL or 3MF input\n".to_owned(),
                ));
            }
        }
        let repeat = if args.clone_objects.is_empty() {
            1
        } else {
            usize::from(crate::direct_stl::clone_objects::count(
                args, index, &report,
            )?)
        };
        for _ in 0..repeat {
            text.push_str(&piece);
        }
    }
    if has_presets && loaded.is_none() {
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
        .validate(&report)?;
    }
    crate::failure::technology_without_presets(args, &report)?;
    Ok((text, upward_report))
}

pub(super) fn print_info_only(
    args: &mut DirectSliceArgs,
    admission: &mut crate::first_3mf::Admission,
) -> Result<Vec<String>, CliFailure> {
    let (text, upward) = info_text(args, admission)?;
    print_text(&text)?;
    Ok(upward)
}
