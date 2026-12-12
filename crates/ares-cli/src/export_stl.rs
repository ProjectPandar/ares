use std::{
    fs,
    path::{Path, PathBuf},
};

use ares_core::{LoadSettingsFile, LoadSettingsRequest, SliceError};

use crate::{
    CliFailure, SliceArgs, args::DirectSliceArgs, failure::StlExportFailure,
    preset_sources::borrow_preset_labels,
};

struct ExportRequest<'a> {
    inputs: &'a [PathBuf],
    outputdir: &'a Path,
    export_stls: Option<&'a Path>,
    repair: bool,
    convert_unit: bool,
    orient: bool,
    arrange_default: bool,
    arrange_options: (bool, Option<bool>),
    allow_newer_file: bool,
    load_settings: Vec<&'a str>,
    load_filaments: Vec<&'a str>,
}

pub(crate) fn requested(args: &SliceArgs) -> bool {
    args.export_stl.is_some() || args.export_stls.is_some() || args.repair.is_some()
}

pub(super) fn run(args: &SliceArgs) -> Result<(), CliFailure> {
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
        (args.selection.is_some(), "--slice"),
        (args.min_save.is_some(), "--min-save"),
        (args.load_slicedata.is_some(), "--load-slicedata"),
        (args.export_slicedata.is_some(), "--export-slicedata"),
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
        inputs: &args.inputs,
        outputdir,
        export_stls: args.export_stls.as_deref(),
        repair: args.repair.unwrap_or_default(),
        convert_unit: false,
        orient: false,
        arrange_default: false,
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
    })
}

pub(super) fn run_direct(args: &DirectSliceArgs) -> Result<(), CliFailure> {
    let outputdir = args.outputdir.as_deref().unwrap_or_else(|| Path::new("."));
    let plural = args.export_stls.is_some();
    let raw = args.arrange.disabled(); // OrcaSlicer.cpp:5051-5066: `--arrange 0` keeps raw placement.
    let blocked = |input: &PathBuf| {
        let ext = input.extension();
        !ext.is_some_and(|e| e.eq_ignore_ascii_case("stl"))
            && !(raw && ext.is_some_and(|e| e.eq_ignore_ascii_case("3mf")))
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
    // the arranged route also serves plural STL inputs.
    let all_stl = args.inputs.iter().all(|input| {
        input
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("stl"))
    });
    let arrange_default = !args.arrange.disabled() && all_stl;
    let plain_raw_convert =
        !plural && raw && args.inputs.len() == 1 && !all_stl && !blocked(&args.inputs[0]);
    reject_unsupported(
        outputdir,
        &[
            (args.arrange.forced() && !arrange_default, "--arrange"),
            (
                args.orient.is_some_and(|value| value != 0) && !arrange_default && !all_stl,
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
                args.convert_unit && !arrange_default && !all_stl && !plain_raw_convert,
                "--convert-unit",
            ),
        ],
    )?;
    export(ExportRequest {
        inputs: &args.inputs,
        outputdir,
        export_stls: args.export_stls.as_deref(),
        repair: args.repair == Some(true),
        convert_unit: args.convert_unit,
        orient: args.orient == Some(1),
        arrange_default,
        arrange_options: (args.arrange.allow_rotations, args.arrange.align_to_y_axis),
        allow_newer_file: args.allow_newer_file,
        load_settings: args
            .load_settings
            .as_deref()
            .map(borrow_preset_labels)
            .unwrap_or_default(),
        load_filaments: borrow_preset_labels(args.load_filaments.as_deref().unwrap_or_default()),
    })
}

fn reject_unsupported(outputdir: &Path, options: &[(bool, &str)]) -> Result<(), CliFailure> {
    if let Some((_, option)) = options.iter().find(|(present, _)| *present) {
        return Err(stl_failure(
            &outputdir.join("result.stl"),
            StlExportFailure::Unsupported,
            format!("unsupported STL export option {option}"),
        ));
    }
    Ok(())
}

fn stl_failure(report_path: &Path, kind: StlExportFailure, detail: String) -> CliFailure {
    #[cfg(not(target_os = "linux"))]
    let _ = report_path;
    CliFailure::stl_export(
        #[cfg(target_os = "linux")]
        report_path,
        kind,
        detail,
    )
}

fn export(args: ExportRequest<'_>) -> Result<(), CliFailure> {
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
    if let Some((bytes, filename)) = files.first()
        && Path::new(filename)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
    {
        crate::check_positional_project_version(bytes, args.allow_newer_file, &report_path)?;
    }
    let artifacts = if args.arrange_default && !files.is_empty() {
        validate_presets(&args.load_settings, &args.load_filaments, &report_path)?;
        let settings_files = crate::preset_sources::read_preset_files(&args.load_settings)?;
        let filament_files = crate::preset_sources::read_preset_files(&args.load_filaments)?;
        let settings = crate::preset_sources::as_load_settings_files(&settings_files);
        let filaments = crate::preset_sources::as_load_settings_files(&filament_files);
        let presets = LoadSettingsRequest {
            loaded_sources: None,
            settings: &settings,
            filaments: &filaments,
        };
        if args.convert_unit {
            ares_core::export_stls_arranged_with_unit_conversion(
                files
                    .iter()
                    .map(|(bytes, filename)| (bytes.as_slice(), *filename)),
                presets,
                args.orient,
                args.arrange_options,
            )
        } else {
            ares_core::export_stls_arranged(
                files
                    .iter()
                    .map(|(bytes, filename)| (bytes.as_slice(), *filename)),
                presets,
                args.orient,
                args.arrange_options,
            )
        }
    } else if args.convert_unit {
        ares_core::export_stls_with_unit_conversion(
            files
                .iter()
                .map(|(bytes, filename)| (bytes.as_slice(), *filename)),
            args.orient,
        )
    } else {
        ares_core::export_stls(
            files
                .iter()
                .map(|(bytes, filename)| (bytes.as_slice(), *filename)),
            args.repair,
            args.orient,
        )
    }
    .map_err(|err| match err {
        SliceError::UnsupportedProjectFeature(reason) => failure(
            StlExportFailure::Unsupported,
            format!("unsupported {reason}"),
        ),
        _ => failure(StlExportFailure::Input, err.to_string()),
    })?;
    if !(args.arrange_default && !files.is_empty()) {
        validate_presets(&args.load_settings, &args.load_filaments, &report_path)?;
    }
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
    fs::create_dir_all(&dir).map_err(|err| write_failed(&dir, err))?;
    for artifact in artifacts {
        let path = dir.join(artifact.filename);
        fs::write(&path, artifact.bytes).map_err(|err| write_failed(&path, err))?;
    }
    #[cfg(target_os = "linux")]
    let _ = crate::result_json::ResultJson {
        strict_mode: false,
        return_code: 0,
        error_string: "Success.",
        plate_index: 0,
        layer_height: 0.0,
        wall_loops: 0,
        sparse_infill_density: 0.0,
        upward_machines: &[],
        downward_machines: &[],
        sliced_plates: &[],
        warnings: &[],
    }
    .write(&report_path);
    Ok(())
}

fn validate_presets(
    settings: &[&str],
    filaments: &[&str],
    report: &Path,
) -> Result<(), CliFailure> {
    let preset_error = |code, message, stderr| {
        CliFailure::export_failure(
            #[cfg(target_os = "linux")]
            report,
            (code, message),
            stderr,
        )
    };
    #[cfg(not(target_os = "linux"))]
    let _ = report;
    let invalid = |stderr| {
        preset_error(
            -5,
            "The input preset file is invalid and can not be parsed.",
            stderr,
        )
    };
    let read = |label: &str| {
        fs::read_to_string(label).map_err(|err| match err.kind() {
            std::io::ErrorKind::NotFound => preset_error(
                -3,
                "The input files to the slicer are not found.",
                format!("operator(): can not find setting file: {label}\n"),
            ),
            _ => invalid(String::new()),
        })
    };

    let filaments = filaments.iter().copied().filter(|label| !label.is_empty());
    let settings = settings
        .iter()
        .copied()
        .map(|label| read(label).map(|json| (label, json)))
        .collect::<Result<Vec<_>, _>>()?;
    let filaments = filaments
        .map(|label| read(label).map(|json| (label, json)))
        .collect::<Result<Vec<_>, _>>()?;
    fn preset_files<'a>(files: &'a [(&str, String)]) -> Vec<LoadSettingsFile<'a>> {
        files
            .iter()
            .map(|(label, json)| LoadSettingsFile {
                label,
                json,
                source_identity: None,
            })
            .collect()
    }
    ares_core::validate_stl_export_presets(&LoadSettingsRequest {
        loaded_sources: None,
        settings: &preset_files(&settings),
        filaments: &preset_files(&filaments),
    })
    .map_err(|err| {
        invalid(match err {
            SliceError::InvalidInput(detail) if detail.starts_with("duplicate ") => {
                format!("{detail}\n")
            }
            _ => String::new(),
        })
    })
}
