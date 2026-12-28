use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use ares_core::CliPresetProject;

use crate::args::DirectSliceArgs;

pub(super) fn selection(args: &DirectSliceArgs) -> i32 {
    args.selection
        .expect("--slice is required without a subcommand")
}

pub(super) fn output_path(args: &DirectSliceArgs, selection: i32) -> PathBuf {
    args.outputdir
        .as_deref()
        .unwrap_or_else(|| Path::new(""))
        .join(format!("plate_{}.gcode", selection.max(1)))
}

pub(super) fn read_input(
    args: &DirectSliceArgs,
    output: &Path,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(Arc<Vec<u8>>, Option<CliPresetProject>), crate::failure::CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    let (preloaded_bytes, preloaded_project) = admission.take_with_bytes();
    let bytes = match preloaded_bytes {
        Some(bytes) => bytes,
        None => match std::fs::read(&args.inputs[0]) {
            Ok(bytes) => Arc::new(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(crate::failure::CliFailure::missing_input(
                    &args.inputs[0],
                    #[cfg(target_os = "linux")]
                    output,
                ));
            }
            Err(error) => return Err(error.into()),
        },
    };
    Ok((bytes, preloaded_project))
}

pub(super) fn saved_project_info(
    project: Option<&CliPresetProject>,
    bytes: &Arc<Vec<u8>>,
    input: &Path,
    args: &DirectSliceArgs,
    report: &Path,
) -> Result<Option<String>, crate::failure::CliFailure> {
    if !args.info {
        return Ok(None);
    }
    let filename = input
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("input.3mf");
    let transforms = args.saved_transform.ordered();
    let owned = if !transforms.is_empty() || project.is_none() {
        let mut model =
            CliPresetProject::open_3mf_named(Arc::clone(bytes), args.allow_newer_file, filename)
                .and_then(CliPresetProject::into_project)
                .map_err(|error| {
                    crate::failure::slice_error_to_failure(
                        error,
                        report,
                        #[cfg(target_os = "linux")]
                        0,
                    )
                })?;
        if let Some(model) = model.as_mut()
            && !transforms.is_empty()
        {
            model
                .apply_cli_saved_transforms(None, transforms)
                .map_err(|error| {
                    crate::failure::slice_error_to_failure(
                        error,
                        report,
                        #[cfg(target_os = "linux")]
                        0,
                    )
                })?;
        }
        model
    } else {
        None
    };
    let Some(model) = owned
        .as_ref()
        .or_else(|| project.and_then(CliPresetProject::project))
    else {
        return Ok(None);
    };
    let mut text = String::new();
    for object in model.objects() {
        text.push_str(&object.print_info_for_source(filename).map_err(|error| {
            crate::cli_info::info_failure(
                error,
                #[cfg(target_os = "linux")]
                report,
            )
        })?);
    }
    Ok(Some(text))
}

pub(super) fn print_deferred_info(
    args: &DirectSliceArgs,
    info_text: Option<&str>,
) -> Result<(), crate::failure::CliFailure> {
    if !args.actions.help_between_info_and_slice()
        && let Some(text) = info_text
    {
        crate::cli_info::print_text(text)?;
    }
    Ok(())
}
