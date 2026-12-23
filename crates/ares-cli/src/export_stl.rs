use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use ares_core::{ConfigOverrides, SliceError};

use crate::{
    CliFailure, SliceArgs,
    args::DirectSliceArgs,
    diagnostics::DiagnosticLog,
    failure::{
        StlExportFailure, is_preset_stage_error, preset_stage_failure, slice_error_to_failure,
    },
    preset_sources::{as_load_settings_files, borrow_preset_labels},
};

mod routes;
mod validate;
pub(crate) use routes::{requested, run_direct};
use validate::{ExportRequest, load_presets, reject_unsupported, stl_failure};

pub(super) fn run(
    args: &SliceArgs,
    diagnostics: &mut DiagnosticLog,
    write_report: bool,
) -> Result<(), CliFailure> {
    let outputdir = args.outputdir.as_deref().unwrap_or_else(|| Path::new("."));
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
        (args.arrange.is_some_and(|value| value != 0), "--arrange"),
        (args.orient.is_some_and(|value| value != 0), "--orient"),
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
    export(ExportRequest {
        diagnostics,
        inputs: &args.inputs,
        outputdir,
        export_stls: args.export_stls.as_deref(),
        datadir: args.datadir.as_deref(),
        repair: args.repair.unwrap_or_default(),
        convert_unit: false,
        orient: false,
        arrange: ares_core::CliArrangeMode::Disable,
        arrange_options: (false, None),
        allow_newer_file: args.allow_newer_file,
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
        normative_check: args.project_actions.normative_check,
    })
}

pub(super) fn run_direct_with_report(
    args: &mut DirectSliceArgs,
    write_report: bool,
) -> Result<(), CliFailure> {
    let outputdir = args.outputdir.as_deref().unwrap_or_else(|| Path::new("."));
    let plural = args.export_stls.is_some();
    let raw = args.arrange.disabled(); // OrcaSlicer.cpp:5051-5066: `--arrange 0` keeps raw placement.
    let blocked = |input: &PathBuf| {
        let ext = input.extension();
        !ext.is_some_and(|e| e.eq_ignore_ascii_case("stl"))
            && !ext.is_some_and(|e| e.eq_ignore_ascii_case("3mf"))
    };
    if !plural && let Some(input) = args.inputs.iter().find(|input| blocked(input)) {
        // Upstream dispatches by extension (Model.cpp read_from_file): the
        // unknown-format error is only its final else. Formats it loads but
        // this route does not port yet stay a loud deferral instead.
        let extension = input
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        const DEFERRED: &[&str] = &[
            "obj", "amf", "3mf", "svg", "drc", "glb", "gltf", "fbx", "step", "stp", "oltp", "usd",
            "usda", "usdc", "usdz", "abc", "ply",
        ];
        let label = if input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase()
            .ends_with(".amf.xml")
        {
            "amf.xml"
        } else {
            extension.as_str()
        };
        if label == "amf.xml" || DEFERRED.contains(&extension.as_str()) {
            return Err(stl_failure(
                &outputdir.join("result.stl"),
                StlExportFailure::Unsupported,
                format!("unsupported STL export input format .{label}: deferred"),
            ));
        }
        return Err(CliFailure::export_failure(
            #[cfg(target_os = "linux")]
            &outputdir.join("result.stl"),
            (-6, "The input model file to the slicer can not be parsed."),
            format!(
                "{}: Unknown file format: input file must have .stl, .obj, or .amf(.xml) extension.\n",
                input.display()
            ),
        ));
    }
    // OrcaSlicer.cpp:1545,5051-5066: only an explicit --arrange 0 disables
    // the default arrange; omitted/auto values keep it armed. The
    // singular and plural actions share the pipeline (`:6398-6412`), so
    // the arranged route also serves plural STL and plain 3MF inputs.
    let all_stl = args.inputs.iter().all(|input| {
        input
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("stl"))
    });
    let all_stl_or_plain = args.inputs.iter().all(|input| {
        input
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("stl") || ext.eq_ignore_ascii_case("3mf"))
    });
    let arrange_default = !args.arrange.disabled() && all_stl_or_plain;
    let plain_raw_convert = raw && !all_stl && args.inputs.iter().all(|input| !blocked(input));
    let plain_arranged_convert = arrange_default && !all_stl;
    reject_unsupported(
        outputdir,
        &[
            (args.arrange.forced() && !arrange_default, "--arrange"),
            (
                args.orient.is_some_and(|value| value != 0) && !all_stl_or_plain,
                "--orient",
            ),
            (args.export_statistics, "--export-statistics"),
            (args.mtcpp.is_some(), "--mtcpp"),
            (args.enable_timelapse, "--enable-timelapse"),
            (args.uptodate, "--uptodate"),
            (args.uptodate_settings.is_some(), "--uptodate-settings"),
            (args.uptodate_filaments.is_some(), "--uptodate-filaments"),
            (args.load_defaultfila, "--load-defaultfila"),
            (args.filament_map.is_some(), "--filament-map"),
            (args.filament_nozzle_map.is_some(), "--filament-nozzle-map"),
            (args.filament_volume_map.is_some(), "--filament-volume-map"),
            (args.nozzle_volume_type.is_some(), "--nozzle-volume-type"),
            (
                args.convert_unit && !all_stl && !plain_raw_convert && !plain_arranged_convert,
                "--convert-unit",
            ),
        ],
    )?;
    let technology =
        crate::failure::technology_without_presets(args, &outputdir.join("result.stl"));
    let overrides = std::mem::take(&mut args.print_overrides);
    let strict_mode = args.strict_enabled();
    export(ExportRequest {
        diagnostics: &mut args.diagnostics,
        inputs: &args.inputs,
        outputdir,
        export_stls: args.export_stls.as_deref(),
        datadir: args.datadir.as_deref(),
        repair: args.repair == Some(true),
        convert_unit: args.convert_unit,
        orient: args.orient == Some(1),
        arrange: args.arrange.core_mode(),
        arrange_options: (args.arrange.allow_rotations, args.arrange.align_to_y_axis),
        allow_newer_file: args.allow_newer_file,
        load_settings: args
            .load_settings
            .as_deref()
            .map(borrow_preset_labels)
            .unwrap_or_default(),
        load_filaments: borrow_preset_labels(args.load_filaments.as_deref().unwrap_or_default()),
        technology,
        overrides,
        adopt_stl: all_stl,
        write_report,
        strict_mode,
        normative_check: args.project_actions.normative_check,
    })
}

fn export(mut args: ExportRequest<'_>) -> Result<(), CliFailure> {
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
