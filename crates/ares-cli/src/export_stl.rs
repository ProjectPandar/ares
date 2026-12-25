use std::{fs, io::Write, path::Path};

use ares_core::{ConfigOverrides, SliceError};

use crate::{
    CliFailure, SliceArgs,
    diagnostics::DiagnosticLog,
    failure::{StlExportFailure, is_preset_stage_error, preset_stage_failure},
    preset_sources::as_load_settings_files,
};

mod inputs;
mod routes;
mod validate;
pub(super) use routes::run_direct_with_report;
pub(crate) use routes::{requested, run_direct};
use validate::{
    ExportRequest, load_presets, reject_unloadable_inputs, reject_unsupported, stl_failure,
};

pub(super) fn run(
    args: &SliceArgs,
    diagnostics: &mut DiagnosticLog,
    write_report: bool,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    let outputdir = args.outputdir.as_deref().unwrap_or_else(|| Path::new("."));
    reject_unloadable_inputs(&args.inputs, outputdir)?;
    let unsupported = [
        (
            args.export_stl.is_none() && args.export_stls.is_none(),
            "--repair without an STL export action",
        ),
        (
            args.export_stl.is_some() && args.export_stls.is_some(),
            "--export-stl with --export-stls",
        ),
        (args.min_save.is_some(), "--min-save"),
        (args.plate.is_some(), "--plate"),
        (args.dump_moves.is_some(), "--dump-moves"),
        (args.overrides.is_some(), "--overrides"),
        (args.options.is_some(), "--options"),
        (args.output.is_some(), "-o"),
        (
            args.project_preset_catalog.is_some(),
            "--project-preset-catalog",
        ),
        (args.resources_dir.is_some(), "--resources-dir"),
        (args.progress, "--progress"),
    ];
    reject_unsupported(outputdir, &unsupported)?;
    export(
        ExportRequest {
            diagnostics,
            inputs: &args.inputs,
            outputdir,
            export_stls: args.export_stls.as_deref(),
            datadir: args.datadir.as_deref(),
            repair: args.repair.unwrap_or_default(),
            convert_unit: args.convert_unit,
            orient: args.orient == Some(1),
            arrange: match args.arrange {
                Some(0) => ares_core::CliArrangeMode::Disable,
                Some(1) => ares_core::CliArrangeMode::Force,
                _ => ares_core::CliArrangeMode::Auto,
            },
            arrange_options: (args.allow_rotations, args.align_to_y_axis),
            allow_multicolor_oneplate: args.allow_multicolor_oneplate,
            allow_newer_file: args.allow_newer_file,
            uptodate: args.uptodate,
            uptodate_settings: args.uptodate_settings.as_deref(),
            uptodate_filaments: args.uptodate_filaments.as_deref(),
            enable_timelapse: false,
            skip_modified_gcodes: args.project_actions.skip_modified_gcodes,
            load_settings: args
                .load_settings
                .as_deref()
                .map(crate::split_native_list)
                .unwrap_or_default(),
            load_filaments: args
                .load_filaments
                .as_deref()
                .map(crate::split_native_list)
                .unwrap_or_default(),
            technology: Ok(()),
            overrides: ConfigOverrides::default(),
            adopt_stl: false,
            write_report,
            strict_mode: false,
        },
        admission,
    )
}

fn export(
    mut args: ExportRequest<'_>,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    let report_path = args.outputdir.join("result.stl");
    let failure = |kind, detail| stl_failure(&report_path, kind, detail);
    let inputs::ReadInputs { files, stl_models } =
        inputs::take_inputs(args.inputs, &report_path, admission)?;
    args.technology?;
    let saved_any = files
        .iter()
        .any(|(bytes, filename)| ares_core::is_saved_project_input(bytes, filename));
    validate::reject_newer_project(&files, args.allow_newer_file, &report_path)?;
    let all_stl_or_plain = files.iter().all(|(_, filename)| {
        let extension = Path::new(filename).extension();
        extension.is_some_and(|ext| {
            ["stl", "oltp", "3mf", "obj", "amf", "drc"]
                .iter()
                .any(|name| ext.eq_ignore_ascii_case(name))
        })
    });
    let all_stl = files.iter().all(|(_, filename)| {
        Path::new(filename)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("stl") || ext.eq_ignore_ascii_case("oltp"))
    });
    let arranged = !args.arrange.disabled() && all_stl_or_plain && !saved_any && !files.is_empty();
    let saved_presets =
        saved_any && (!args.load_settings.is_empty() || !args.load_filaments.is_empty());
    let loaded = if arranged || saved_presets {
        Some(load_presets(
            args.datadir,
            (&args.load_settings, &args.load_filaments),
            (&mut args.overrides, args.adopt_stl),
            &report_path,
            &mut *args.diagnostics,
        )?)
    } else {
        None
    };
    let raw_stl = loaded.is_none();
    let inputs = files
        .iter()
        .map(|(bytes, filename)| (bytes.as_slice(), *filename))
        .collect::<Vec<_>>();
    let source_paths = args
        .inputs
        .iter()
        .map(|path| {
            crate::positional_warnings::resolve_input(path)
                .display()
                .to_string()
        })
        .collect::<Vec<_>>();
    let inputs_paths = inputs
        .iter()
        .copied()
        .zip(&source_paths)
        .map(|((input, filename), path)| (input, filename, path.as_str()))
        .collect::<Vec<_>>();
    let preloaded = admission.take();
    let mut saved_upward = None;
    let artifacts = if saved_any && let [(input, _)] = files.as_slice() {
        let marked = ares_core::saved_project_is_bbl_family(input);
        let options = ares_core::SavedStlExportOptions {
            convert_unit: args.convert_unit,
            repair: args.repair,
            orient: args.orient,
            arrange: args.arrange.forced() || (!args.arrange.disabled() && !marked),
            allow_rotations: args.arrange_options.0,
            allow_multicolor_oneplate: args.allow_multicolor_oneplate,
            enable_timelapse: args.enable_timelapse,
        };
        let input_path = source_paths.first().map_or("", String::as_str);
        if let Some(project) = preloaded {
            let settings = loaded
                .as_ref()
                .map(|presets| as_load_settings_files(&presets.settings))
                .unwrap_or_default();
            let filaments = loaded
                .as_ref()
                .map(|presets| as_load_settings_files(&presets.filaments))
                .unwrap_or_default();
            let presets = ares_core::LoadSettingsRequest {
                settings: &settings,
                filaments: &filaments,
                loaded_sources: loaded.as_ref().map(|presets| &presets.sources),
                overrides: &args.overrides,
            };
            let refresh_args = crate::native_refresh::SavedProjectRefresh {
                datadir: args.datadir,
                report: &report_path,
                uptodate: args.uptodate,
                uptodate_settings: args.uptodate_settings,
                uptodate_filaments: args.uptodate_filaments,
                enable_timelapse: args.enable_timelapse,
                skip_modified_gcodes: args.skip_modified_gcodes,
            };
            args.diagnostics.startup_version();
            let (refreshed, upward) = crate::native_refresh::refresh_saved_project(
                project,
                &presets,
                &refresh_args,
                args.diagnostics,
            )?;
            saved_upward = Some(upward);
            ares_core::export_saved_stl_project_from_project(refreshed, input_path, options)
        } else if let Some(loaded) = &loaded {
            let settings = as_load_settings_files(&loaded.settings);
            let filaments = as_load_settings_files(&loaded.filaments);
            let presets = loaded.request(&settings, &filaments, &args.overrides);
            ares_core::export_saved_stl_project(
                input.as_slice(),
                Some(&presets),
                input_path,
                options,
            )
        } else {
            ares_core::export_saved_stl_project(input.as_slice(), None, input_path, options)
        }
    } else if let Some(loaded) = &loaded {
        let settings = as_load_settings_files(&loaded.settings);
        let filaments = as_load_settings_files(&loaded.filaments);
        let presets = loaded.request(&settings, &filaments, &args.overrides);
        if saved_presets {
            ares_core::export_stls_with_presets(inputs.clone(), &presets, args.repair, args.orient)
        } else if all_stl && stl_models.iter().all(Option::is_some) {
            inputs::export_loaded_stls(
                stl_models,
                &files,
                &source_paths,
                presets,
                (
                    args.arrange,
                    args.convert_unit,
                    args.orient,
                    args.repair,
                    args.arrange_options,
                ),
            )
        } else if args.convert_unit {
            ares_core::export_stls_arranged_with_unit_conversion_and_source_paths(
                inputs_paths.clone(),
                presets,
                args.arrange,
                ares_core::StlArrangeOptions {
                    orient: args.orient,
                    repair: args.repair,
                    allow_rotations: args.arrange_options.0,
                    align_to_y_axis: args.arrange_options.1,
                },
            )
        } else {
            ares_core::export_stls_arranged_with_source_paths(
                inputs_paths.clone(),
                presets,
                args.arrange,
                ares_core::StlArrangeOptions {
                    orient: args.orient,
                    repair: args.repair,
                    allow_rotations: args.arrange_options.0,
                    align_to_y_axis: args.arrange_options.1,
                },
            )
        }
    } else if args.convert_unit {
        ares_core::export_stls_with_unit_conversion_and_source_paths(
            inputs_paths.clone(),
            args.repair,
            args.orient,
        )
    } else {
        ares_core::export_stls_with_source_paths(inputs_paths.clone(), args.repair, args.orient)
    }
    .map_err(|err| {
        if saved_any
            && matches!(
                &err,
                SliceError::InvalidInput(message)
                    if message == "The supplied file couldn't be read because it's empty."
            )
        {
            return CliFailure::empty_selected_import(&args.inputs[0], &report_path, err);
        }
        if is_preset_stage_error(&err) {
            return preset_stage_failure(err, &mut *args.diagnostics, &report_path);
        }
        match &err {
            SliceError::ModelRead(_)
                if args.inputs.len() == 1
                    && args.inputs[0]
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("drc")) =>
            {
                CliFailure::invalid_model_input(
                    &args.inputs[0],
                    #[cfg(target_os = "linux")]
                    &report_path,
                )
            }
            SliceError::UnsupportedProjectFeature(reason) => failure(
                StlExportFailure::Unsupported,
                format!("unsupported {reason}"),
            ),
            SliceError::ModelRead(_) if args.inputs.len() == 1 => CliFailure::invalid_model_input(
                &args.inputs[0],
                #[cfg(target_os = "linux")]
                &report_path,
            ),
            SliceError::InvalidInput(detail)
                if args.inputs.len() == 1
                    && matches!(
                        crate::input_extension(&args.inputs[0]).as_deref(),
                        Some("stl" | "3mf")
                    )
                    && detail.starts_with("invalid project model XML:") =>
            {
                CliFailure::invalid_model_input(
                    &args.inputs[0],
                    #[cfg(target_os = "linux")]
                    &report_path,
                )
            }
            SliceError::PostProcessNotSupported | SliceError::InvalidValuesInProject(_) => {
                crate::failure::slice_error_to_failure(
                    err.clone(),
                    &report_path,
                    #[cfg(target_os = "linux")]
                    0,
                )
            }
            SliceError::StlRepairOrderDependentHole => {
                failure(StlExportFailure::Unsupported, err.to_string())
            }
            _ => failure(StlExportFailure::Input, err.to_string()),
        }
    })?;
    let presets = match loaded {
        Some(presets) => presets,
        None => load_presets(
            args.datadir,
            (&args.load_settings, &args.load_filaments),
            (&mut args.overrides, args.adopt_stl),
            &report_path,
            &mut *args.diagnostics,
        )?,
    };
    if raw_stl && all_stl && (!args.load_settings.is_empty() || !args.load_filaments.is_empty()) {
        validate::validate_raw_stages(
            &inputs,
            &presets,
            &args.overrides,
            &report_path,
            &mut *args.diagnostics,
        )?;
    }
    let upward_machines = if let Some(upward) = saved_upward {
        upward
    } else if saved_any && let [(input, _)] = files.as_slice() {
        presets.saved_diagnostics(input, args.diagnostics)?
    } else {
        Vec::new()
    };
    #[cfg(not(target_os = "linux"))]
    let _ = upward_machines;
    let dir = args
        .export_stls
        .filter(|path| !path.as_os_str().is_empty())
        .map_or_else(|| args.outputdir.join("stl"), Path::to_path_buf);
    let write_failed = |path: &Path, err| {
        failure(
            StlExportFailure::Output,
            format!("Model export to {} failed: {err}", path.display()),
        )
    };
    if !artifacts.is_empty() {
        fs::create_dir_all(&dir).map_err(|err| write_failed(&dir, err))?;
    }
    if let Some(reason) = artifacts
        .iter()
        .find_map(|artifact| artifact.settings_parse_error.as_deref())
    {
        args.diagnostics.embedded_settings_parse_error(reason);
    }
    for artifact in artifacts {
        let path = dir.join(artifact.filename);
        // Format/STL.cpp:43–56 ignores the binary writer's failed open.
        let Ok(mut file) = fs::File::create(&path) else {
            let filename = path.strip_prefix(".").unwrap_or(&path);
            args.diagnostics.error(format_args!(
                "its_write_stl_binary: Couldn't open {} for writing",
                filename.display()
            ));
            continue;
        };
        file.write_all(&artifact.bytes)
            .map_err(|err| write_failed(&path, err))?;
    }
    validate::write_report(
        &report_path,
        &upward_machines,
        args.write_report,
        args.strict_mode,
    );
    Ok(())
}
