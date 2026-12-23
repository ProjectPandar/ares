use std::{fs, io::Write, path::Path};

use ares_core::SliceError;

use crate::{
    CliFailure,
    failure::{
        StlExportFailure, is_preset_stage_error, preset_stage_failure, slice_error_to_failure,
    },
    preset_sources::as_load_settings_files,
};

use super::validate::{self, ExportRequest, load_presets, stl_failure};

pub(super) fn export(mut args: ExportRequest<'_>) -> Result<(), CliFailure> {
    let report_path = args.outputdir.join("result.stl");
    let failure = |kind, detail| stl_failure(&report_path, kind, detail);
    let files = args
        .inputs
        .iter()
        .map(|path| {
            let bytes = fs::read(path).map_err(|err| match err.kind() {
                std::io::ErrorKind::NotFound => CliFailure::missing_input(
                    path,
                    #[cfg(target_os = "linux")]
                    &report_path,
                ),
                _ => failure(StlExportFailure::Input, err.to_string()),
            })?;
            let filename = path
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or_else(|| {
                    failure(
                        StlExportFailure::Unsupported,
                        "invalid source filename".to_owned(),
                    )
                })?;
            Ok((bytes, filename))
        })
        .collect::<Result<Vec<_>, CliFailure>>()?;
    args.technology?;
    if let Some((bytes, filename)) = files.first()
        && Path::new(filename)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
    {
        crate::check_positional_project_version(bytes, args.allow_newer_file, &report_path)?;
    }
    let context = ares_core::SlicerContext::new(0).with_normative_check(args.normative_check);
    for (bytes, filename) in &files {
        if !filename.to_ascii_lowercase().ends_with(".3mf") {
            continue;
        }
        if let Ok(project) = ares_core::CliPresetProject::open_3mf(bytes, args.allow_newer_file) {
            project.check_post_process(&context).map_err(|error| {
                slice_error_to_failure(
                    error,
                    &report_path,
                    #[cfg(target_os = "linux")]
                    0,
                )
            })?;
        }
    }
    let saved_any = files
        .iter()
        .any(|(bytes, filename)| ares_core::is_saved_project_input(bytes, filename));
    if saved_any && args.arrange.forced() {
        return Err(failure(
            StlExportFailure::Unsupported,
            "unsupported STL export option --arrange".to_owned(),
        ));
    }
    let all_stl_or_plain = files.iter().all(|(_, filename)| {
        let extension = Path::new(filename).extension();
        extension
            .is_some_and(|ext| ext.eq_ignore_ascii_case("stl") || ext.eq_ignore_ascii_case("3mf"))
    });
    let all_stl = files.iter().all(|(_, filename)| {
        Path::new(filename)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("stl"))
    });
    let arranged = !args.arrange.disabled() && all_stl_or_plain && !saved_any && !files.is_empty();
    // Only a replacement printer can change the saved bed placement.
    let saved_presets = saved_any && !args.convert_unit && !args.load_settings.is_empty();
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
    let artifacts = if let Some(loaded) = &loaded {
        let settings = as_load_settings_files(&loaded.settings);
        let filaments = as_load_settings_files(&loaded.filaments);
        let presets = loaded.request(&settings, &filaments, &args.overrides);
        if saved_presets {
            ares_core::export_stls_with_presets_normative(
                inputs.clone(),
                &presets,
                args.repair,
                args.orient,
                args.normative_check,
            )
        } else if args.convert_unit {
            ares_core::export_stls_arranged_with_unit_conversion(
                inputs.clone(),
                presets,
                args.arrange,
                args.orient,
                args.arrange_options,
            )
        } else {
            ares_core::export_stls_arranged_with_source_paths(
                inputs
                    .iter()
                    .copied()
                    .zip(&source_paths)
                    .map(|((input, filename), path)| (input, filename, path.as_str())),
                presets,
                args.arrange,
                args.orient,
                args.arrange_options,
            )
        }
    } else if args.convert_unit {
        ares_core::export_stls_with_unit_conversion(inputs.clone(), args.orient)
    } else {
        ares_core::export_stls(inputs.clone(), args.repair, args.orient)
    }
    .map_err(|err| {
        if is_preset_stage_error(&err) {
            return preset_stage_failure(err, &mut *args.diagnostics, &report_path);
        }
        match err {
            SliceError::UnsupportedProjectFeature(reason) => failure(
                StlExportFailure::Unsupported,
                format!("unsupported {reason}"),
            ),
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
    let upward_machines = if saved_any && let [(input, _)] = files.as_slice() {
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
