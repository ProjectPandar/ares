use std::{fs, io, path::Path};

use ares_core::{CustomGCodeInfo, SlicerContext, gcode_processor::CustomGCodeType};

use crate::{args::DirectSliceArgs, failure::CliFailure};

pub(super) fn load<'a>(
    context: SlicerContext<'a>,
    path: Option<&Path>,
    output: &Path,
    plate_index: i32,
) -> Result<SlicerContext<'a>, CliFailure> {
    load_with_filter(context, path, output, plate_index, false)
}

pub(super) fn load_direct_stl<'a>(
    context: SlicerContext<'a>,
    args: &DirectSliceArgs,
    output: &Path,
) -> Result<SlicerContext<'a>, CliFailure> {
    let actions = &args.project_actions;
    load_with_filter(
        context,
        actions.load_custom_gcodes.as_deref(),
        output,
        0,
        actions.skip_modified_gcodes,
    )
}

pub(super) fn read(
    path: Option<&Path>,
    output: &Path,
    skip_custom: bool,
) -> Result<Option<CustomGCodeInfo>, CliFailure> {
    let Some(path) = path.filter(|path| !path.as_os_str().is_empty()) else {
        return Ok(None);
    };
    let malformed = |detail: &str| {
        CliFailure::invalid_preset_file(output).with_stderr(format!(
            "run:Loading custom-gcode file \"{}\" failed: {detail}\n",
            path.display()
        ))
    };
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(CliFailure::missing_input(
                path,
                #[cfg(target_os = "linux")]
                output,
            )
            .with_stderr(format!(
                "run: can not find custom_gcode file: {}\n",
                path.display()
            )));
        }
        Err(error) => return Err(malformed(&error.to_string())),
    };
    let mut info = CustomGCodeInfo::from_json_bytes(&bytes).map_err(|detail| malformed(&detail))?;
    // OrcaSlicer.cpp:4104–4134 filters typed events after the external JSON is loaded.
    if skip_custom {
        info.gcodes
            .retain(|item| item.kind != CustomGCodeType::Custom);
    }
    Ok(Some(info))
}

fn load_with_filter<'a>(
    context: SlicerContext<'a>,
    path: Option<&Path>,
    output: &Path,
    plate_index: i32,
    skip_custom: bool,
) -> Result<SlicerContext<'a>, CliFailure> {
    let Some(info) = read(path, output, skip_custom)? else {
        return Ok(context);
    };
    Ok(context.with_custom_gcodes(plate_index, info))
}
