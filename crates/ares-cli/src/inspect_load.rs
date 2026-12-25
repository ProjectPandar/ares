use std::{ffi::OsStr, fs, io, path::Path, sync::Arc};

use ares_core::{CliInspectOptions, Project};

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slice_error_to_failure},
};

pub(super) fn load(
    args: &mut DirectSliceArgs,
    output: &Path,
    admission: &mut crate::first_3mf::Admission,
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
    let mut inputs: Vec<(Arc<Vec<u8>>, String)> = Vec::with_capacity(args.inputs.len());
    let mut sources: Vec<String> = Vec::with_capacity(args.inputs.len());
    let mut preloaded = None;
    let mut upward_machines = Vec::new();
    for (index, input_path) in args.inputs.iter().enumerate() {
        let (preloaded_bytes, preloaded_project) = if index == 0 {
            admission.take_saved_with_bytes()
        } else {
            (None, None)
        };
        if let Some(project) = preloaded_project {
            if let Some(project) = project.project() {
                upward_machines = project.upward_compatible_machine().to_vec();
            }
            preloaded = project.into_project().map_err(|error| {
                slice_error_to_failure(
                    error,
                    &report,
                    #[cfg(target_os = "linux")]
                    0,
                )
            })?;
        }
        let input = match preloaded_bytes {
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
        let filename = input_path
            .file_name()
            .map(source_string)
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| "input.stl".to_owned());
        if index > 0
            && crate::input_extension(input_path).as_deref() == Some("3mf")
            && ares_core::is_saved_project_input(&input, &filename)
        {
            ares_core::CliPresetProject::open_3mf(Arc::clone(&input), args.allow_newer_file)
                .map_err(|error| {
                    slice_error_to_failure(
                        error,
                        &report,
                        #[cfg(target_os = "linux")]
                        0,
                    )
                })?;
        }
        inputs.push((input, filename));
        let resolved = crate::positional_warnings::resolve_input(input_path);
        sources.push(source_string(resolved.as_os_str()));
    }
    let refs: Vec<(&[u8], &str)> = inputs
        .iter()
        .map(|(input, filename)| (input.as_slice(), filename.as_str()))
        .collect();
    let options = CliInspectOptions {
        loaded_sources: Some(&loaded_sources),
        transforms: args.saved_transform.ordered(),
        arrange: args.arrange.requested().then(|| args.arrange.core_mode()),
        allow_rotations: args.arrange.allow_rotations,
        align_to_y_axis: args.arrange.align_to_y_axis,
        orient: args.orient == Some(1),
        ensure_on_bed: args.ensure_on_bed == Some(true),
        repair: args.repair == Some(true),
        preloaded,
    };
    let project = ares_core::load_cli_inspect_project_with_options(
        &refs,
        &settings,
        &filaments,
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
    Ok((project, sources, upward_machines))
}

fn source_string(path: &OsStr) -> String {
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
