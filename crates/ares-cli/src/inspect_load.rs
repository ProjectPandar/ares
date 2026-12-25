use std::{ffi::OsStr, path::Path};

use ares_core::{CliInspectOptions, Project};

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slice_error_to_failure},
};

pub(super) struct LoadedInspect {
    pub(super) project: Project,
    pub(super) sources: Vec<String>,
    pub(super) upward: Option<Vec<String>>,
}

pub(super) fn load(
    args: &mut DirectSliceArgs,
    output: &Path,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(Project, Vec<String>), CliFailure> {
    let loaded = load_with_upward(args, output, admission)?;
    Ok((loaded.project, loaded.sources))
}

pub(super) fn load_with_upward(
    args: &mut DirectSliceArgs,
    output: &Path,
    admission: &mut crate::first_3mf::Admission,
) -> Result<LoadedInspect, CliFailure> {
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
    let mut saved_refreshed = false;
    let mut upward_machines = None;
    let models = if admission
        .project()
        .is_some_and(|project| !project.is_plain_3mf())
    {
        let preloaded = admission.take().expect("checked above");
        let presets = ares_core::LoadSettingsRequest {
            settings: &settings,
            filaments: &filaments,
            loaded_sources: Some(&loaded_sources),
            overrides: &args.print_overrides,
        };
        let refresh_args = crate::native_refresh::SavedProjectRefresh {
            datadir: args.datadir.as_deref(),
            report: &report,
            uptodate: args.uptodate,
            uptodate_settings: args.uptodate_settings.as_deref(),
            uptodate_filaments: args.uptodate_filaments.as_deref(),
            enable_timelapse: args.enable_timelapse,
            skip_modified_gcodes: args.project_actions.skip_modified_gcodes,
        };
        let (refreshed, upward) = crate::native_refresh::refresh_saved_project(
            preloaded,
            &presets,
            &refresh_args,
            &mut args.diagnostics,
        )?;
        saved_refreshed = true;
        upward_machines = Some(upward);
        admission.take_models_with_first(
            Some(ares_core::CliModel::Saved(Box::new(refreshed))),
            &report,
        )?
    } else {
        admission.take_models(&report)?
    };
    crate::failure::technology_without_presets(args, &report)?;
    if args.selection.is_none() {
        crate::direct_stl::repetitions::admit(args, &report)?;
    }
    args.saved_transform.validate_scale(&report)?;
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
        loaded_sources: Some(&loaded_sources),
        transforms: args.saved_transform.ordered(),
        arrange: args.arrange.requested().then(|| args.arrange.core_mode()),
        allow_rotations: args.arrange.allow_rotations,
        align_to_y_axis: args.arrange.align_to_y_axis,
        orient: args.orient == Some(1),
        ensure_on_bed: args.ensure_on_bed == Some(true),
        repair: args.repair == Some(true),
        enable_timelapse: args.enable_timelapse,
        saved_refreshed,
        preloaded: None,
    };
    let project = ares_core::load_cli_inspect_project_from_models(
        models,
        &filenames,
        (&settings, &filaments),
        &args.print_overrides,
        options,
    )
    .map_err(|error| match error {
        ares_core::SliceError::GroundFacePointMiss => {
            crate::direct_stl::ground::point_miss_failure(&report, Some(&mut args.diagnostics))
        }
        ares_core::SliceError::FileListInvalidOrder => CliFailure::invalid_file_list_order(&report),
        error => slice_error_to_failure(
            error,
            &report,
            #[cfg(target_os = "linux")]
            0,
        ),
    })?;
    Ok(LoadedInspect {
        project,
        sources,
        upward: upward_machines,
    })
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
