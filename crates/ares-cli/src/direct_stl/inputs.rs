use std::{fs, io, path::Path};

use ares_core::{CliSavedProjectTransform, ImportedStl};

use crate::{args::DirectSliceArgs, failure::CliFailure};

pub(super) fn selects_single_stl(args: &DirectSliceArgs) -> bool {
    args.selection.is_some()
        && matches!(args.inputs.as_slice(), [input]
            if crate::input_extension(input).as_deref() == Some("stl"))
}

pub(super) fn slice_selection(args: &DirectSliceArgs, output: &Path) -> Result<u32, CliFailure> {
    if args.datadir.is_some() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "--datadir requires a saved 3MF project",
        )
        .into());
    }
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    u32::try_from(args.selection.unwrap_or_default()).map_err(|_| {
        if args
            .inputs
            .iter()
            .all(|path| crate::input_extension(path).as_deref() == Some("stl"))
        {
            CliFailure::invalid_slice_selection(
                #[cfg(target_os = "linux")]
                output,
            )
        } else {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected a nonnegative --slice",
            )
            .into()
        }
    })
}

pub(super) fn read(path: &Path, output: &Path) -> Result<Vec<u8>, CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    match fs::read(path) {
        Ok(bytes) => Ok(bytes),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Err(CliFailure::missing_input(
            path,
            #[cfg(target_os = "linux")]
            output,
        )),
        Err(_) => Err(CliFailure::invalid_stl_input(
            path,
            #[cfg(target_os = "linux")]
            output,
        )),
    }
}

pub(super) fn import_stl(
    bytes: &[u8],
    name: &str,
    (path, output): (&Path, &Path),
    convert_unit: bool,
    transforms: &[CliSavedProjectTransform],
) -> Result<ImportedStl, CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    let mut model = ImportedStl::read(bytes, name).map_err(|_| {
        CliFailure::invalid_stl_input(
            path,
            #[cfg(target_os = "linux")]
            output,
        )
    })?;
    if convert_unit && let Some(unit) = model.infer_unit() {
        model.convert_to_millimeters(unit);
    }
    for &transform in transforms {
        model.apply_cli_transform(transform).map_err(|error| {
            CliFailure::invalid_parameters(
                #[cfg(target_os = "linux")]
                output,
                format!("{error}\n"),
            )
        })?;
    }
    Ok(model)
}
