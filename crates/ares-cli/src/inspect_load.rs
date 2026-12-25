use std::{ffi::OsStr, fs, io, path::Path};

use ares_core::{CliInspectOptions, OrientationDiagnostic, Project};

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slice_error_to_failure},
};

pub(super) fn load(
    args: &mut DirectSliceArgs,
    output: &Path,
    admission: &mut crate::first_3mf::Admission,
    orient: Option<OrientationDiagnostic<'_>>,
) -> Result<(Project, Vec<String>, Vec<String>), CliFailure> {
    let report = output.join("result.json");
    if let Some(message) = args.saved_transform.take_ground_error() {
        return Err(crate::direct_stl::ground::parse_failure_logged(
            message,
            &report,
            &mut args.diagnostics,
        ));
    }
    let settings_files = crate::preset_sources::read_preset_files(
        args.load_settings.as_deref().unwrap_or_default(),
    )?;
    let filament_files = crate::preset_sources::read_preset_files(
        args.load_filaments.as_deref().unwrap_or_default(),
    )?;
    let settings = crate::preset_sources::as_load_settings_files(&settings_files);
    let filaments = crate::preset_sources::as_load_settings_files(&filament_files);
    let loaded_sources = crate::preset_sources::sources_for_slice(
        args.datadir.as_deref(),
        (&settings, &filaments),
        Some(&mut args.diagnostics),
        output,
        #[cfg(target_os = "linux")]
        0,
    )?;
    let upward_machines = admission
        .project()
        .and_then(|project| project.project())
        .map_or_else(Vec::new, |project| {
            project.upward_compatible_machine().to_vec()
        });
    let models = admission.take_models(&report)?;
    let sources: Vec<String> = args
        .inputs
        .iter()
        .map(|input_path| {
            let resolved = crate::positional_warnings::resolve_input(input_path);
            source_string(resolved.as_os_str())
        })
        .collect();
    let filenames = input_filenames(args);
    let filenames: Vec<&str> = filenames.iter().map(String::as_str).collect();
    let options = inspect_options(args, &loaded_sources, orient, None);
    let project = ares_core::load_cli_inspect_project_from_models(
        models,
        &filenames,
        (&settings, &filaments),
        &args.print_overrides,
        options,
    )
    .map_err(|error| map_inspect_error(error, args, &report))?;
    Ok((project, sources, upward_machines))
}

/// The model that an action without a slice sees after `--orient 1`
/// (`OrcaSlicer.cpp:5270-5288`); the action itself logs the preset diagnostics.
pub(super) fn load_oriented(
    args: &mut DirectSliceArgs,
    orient: OrientationDiagnostic<'_>,
) -> Result<Project, CliFailure> {
    let output = args.outputdir.clone().unwrap_or_default();
    let report = output.join("result.json");
    let log = std::mem::replace(
        &mut args.diagnostics,
        crate::diagnostics::DiagnosticLog::silent(),
    );
    let loaded = load_oriented_inner(args, &output, &report, orient);
    args.diagnostics = log;
    loaded
}

fn load_oriented_inner(
    args: &mut DirectSliceArgs,
    output: &Path,
    report: &Path,
    orient: OrientationDiagnostic<'_>,
) -> Result<Project, CliFailure> {
    if let Some(message) = args.saved_transform.take_ground_error() {
        return Err(crate::direct_stl::ground::parse_failure_logged(
            message,
            report,
            &mut args.diagnostics,
        ));
    }
    let settings_files = crate::preset_sources::read_preset_files(
        args.load_settings.as_deref().unwrap_or_default(),
    )?;
    let filament_files = crate::preset_sources::read_preset_files(
        args.load_filaments.as_deref().unwrap_or_default(),
    )?;
    let settings = crate::preset_sources::as_load_settings_files(&settings_files);
    let filaments = crate::preset_sources::as_load_settings_files(&filament_files);
    let loaded_sources = crate::preset_sources::sources_for_slice(
        args.datadir.as_deref(),
        (&settings, &filaments),
        Some(&mut args.diagnostics),
        output,
        #[cfg(target_os = "linux")]
        0,
    )?;
    let filenames = input_filenames(args);
    let mut inputs = Vec::with_capacity(args.inputs.len());
    for (input_path, filename) in args.inputs.iter().zip(filenames) {
        let bytes = fs::read(input_path).map_err(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                CliFailure::missing_input(
                    input_path,
                    #[cfg(target_os = "linux")]
                    &output.join("plate_1.gcode"),
                )
            } else {
                error.into()
            }
        })?;
        inputs.push((bytes, filename));
    }
    let mut preloaded = None;
    if let Some((bytes, filename)) = inputs.first()
        && crate::input_extension(&args.inputs[0]).as_deref() == Some("3mf")
    {
        let opened =
            ares_core::CliPresetProject::open_3mf(bytes.clone(), args.allow_newer_file, filename)
                .map_err(|error| {
                slice_error_to_failure(
                    error,
                    report,
                    #[cfg(target_os = "linux")]
                    0,
                )
            })?;
        if !opened.is_plain_3mf() {
            preloaded = opened.into_project().map_err(|error| {
                slice_error_to_failure(
                    error,
                    report,
                    #[cfg(target_os = "linux")]
                    0,
                )
            })?;
        }
    }
    let refs: Vec<(&[u8], &str)> = inputs
        .iter()
        .map(|(bytes, filename)| (bytes.as_slice(), filename.as_str()))
        .collect();
    let options = inspect_options(args, &loaded_sources, Some(orient), preloaded);
    ares_core::load_cli_inspect_project_with_options(
        &refs,
        &settings,
        &filaments,
        &args.print_overrides,
        options,
    )
    .map_err(|error| map_inspect_error(error, args, report))
}

fn input_filenames(args: &DirectSliceArgs) -> Vec<String> {
    args.inputs
        .iter()
        .map(|input_path| {
            input_path
                .file_name()
                .map(source_string)
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| "input.stl".to_owned())
        })
        .collect()
}

fn inspect_options<'a>(
    args: &'a DirectSliceArgs,
    loaded_sources: &'a ares_core::LoadedPresetSources,
    orient: Option<OrientationDiagnostic<'a>>,
    preloaded: Option<Project>,
) -> CliInspectOptions<'a> {
    CliInspectOptions {
        loaded_sources: Some(loaded_sources),
        transforms: args.saved_transform.ordered(),
        arrange: args.arrange.requested().then(|| args.arrange.core_mode()),
        allow_rotations: args.arrange.allow_rotations,
        align_to_y_axis: args.arrange.align_to_y_axis,
        orient,
        ensure_on_bed: args.ensure_on_bed == Some(true),
        repair: args.repair == Some(true),
        preloaded,
    }
}

fn map_inspect_error(
    error: ares_core::SliceError,
    args: &mut DirectSliceArgs,
    report: &Path,
) -> CliFailure {
    match error {
        ares_core::SliceError::InvalidInput(_)
            if let Some(input) = crate::project_checks::unreadable_stl(&args.inputs) =>
        {
            CliFailure::invalid_model_input(
                input,
                #[cfg(target_os = "linux")]
                report,
            )
        }
        ares_core::SliceError::GroundFacePointMiss => {
            crate::direct_stl::ground::point_miss_failure(report, Some(&mut args.diagnostics))
        }
        ares_core::SliceError::FileListInvalidOrder => CliFailure::invalid_file_list_order(report),
        error => slice_error_to_failure(
            error,
            report,
            #[cfg(target_os = "linux")]
            0,
        ),
    }
}

pub(super) fn source_string(path: &OsStr) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;

        ares_core::replace_invalid_utf8(path.as_bytes())
    }
    #[cfg(not(unix))]
    {
        path.to_string_lossy().into_owned()
    }
}
