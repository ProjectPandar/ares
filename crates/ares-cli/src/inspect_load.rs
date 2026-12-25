use std::{ffi::OsStr, path::Path};

use ares_core::{CliInspectOptions, CliModel, Project};

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, preset_stage_failure},
    preset_sources::{ExportPresets, as_load_settings_files, read_preset_files, sources_for_slice},
};

pub(super) fn load(
    args: &mut DirectSliceArgs,
    output: &Path,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(Project, Vec<String>), CliFailure> {
    let report = output.join("result.json");
    let presets = read_presets(args, output)?;
    let has_presets = args.load_settings.is_some() || args.load_filaments.is_some();
    let models = admission.take_models(args, &report, has_presets.then_some(&presets))?;
    load_models_with(args, &report, models, &presets)
}

pub(super) fn load_models(
    args: &mut DirectSliceArgs,
    output: &Path,
    models: Vec<CliModel>,
) -> Result<(Project, Vec<String>), CliFailure> {
    let presets = read_presets(args, output)?;
    load_models_with(args, &output.join("result.json"), models, &presets)
}

fn read_presets(args: &mut DirectSliceArgs, output: &Path) -> Result<ExportPresets, CliFailure> {
    let settings = read_preset_files(args.load_settings.as_deref().unwrap_or_default())?;
    let filaments = read_preset_files(args.load_filaments.as_deref().unwrap_or_default())?;
    let sources = sources_for_slice(
        args.datadir.as_deref(),
        (
            &as_load_settings_files(&settings),
            &as_load_settings_files(&filaments),
        ),
        Some(&mut args.diagnostics),
        output,
        #[cfg(target_os = "linux")]
        0,
    )?;
    Ok(ExportPresets {
        settings,
        filaments,
        sources,
    })
}

/// Load the models with preset files that are already read. A saved first project comes
/// with them merged (`Admission::take_models`).
pub(super) fn load_models_with(
    args: &mut DirectSliceArgs,
    report: &Path,
    models: Vec<CliModel>,
    presets: &ExportPresets,
) -> Result<(Project, Vec<String>), CliFailure> {
    if let Some(message) = args.saved_transform.take_ground_error() {
        return Err(crate::direct_stl::ground::parse_failure_logged(
            message,
            report,
            &mut args.diagnostics,
        ));
    }
    let sources: Vec<String> = args
        .inputs
        .iter()
        .map(|input_path| {
            let resolved = crate::positional_warnings::resolve_input(input_path);
            source_string(resolved.as_os_str())
        })
        .collect();
    let filenames = args
        .inputs
        .iter()
        .map(|input_path| {
            input_path
                .file_name()
                .map(source_string)
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| "input.stl".to_owned())
        })
        .collect::<Vec<_>>();
    let filenames: Vec<&str> = filenames.iter().map(String::as_str).collect();
    let options = CliInspectOptions {
        loaded_sources: Some(&presets.sources),
        transforms: args.saved_transform.ordered(),
        arrange: args.arrange.requested().then(|| args.arrange.core_mode()),
        allow_rotations: args.arrange.allow_rotations,
        align_to_y_axis: args.arrange.align_to_y_axis,
        orient: args.orient == Some(1),
        ensure_on_bed: args.ensure_on_bed == Some(true),
        repair: args.repair == Some(true),
        preloaded: None,
    };
    let project = ares_core::load_cli_inspect_project_from_models(
        models,
        &filenames,
        (
            &as_load_settings_files(&presets.settings),
            &as_load_settings_files(&presets.filaments),
        ),
        &args.print_overrides,
        options,
    )
    .map_err(|error| match error {
        ares_core::SliceError::GroundFacePointMiss => {
            crate::direct_stl::ground::point_miss_failure(report, Some(&mut args.diagnostics))
        }
        ares_core::SliceError::FileListInvalidOrder => CliFailure::invalid_file_list_order(report),
        error => preset_stage_failure(error, &mut args.diagnostics, report),
    })?;
    Ok((project, sources))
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
