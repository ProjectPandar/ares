use std::{io, path::Path};

use ares_core::SliceError;

use crate::{diagnostics::DiagnosticLog, failure::CliFailure};

pub(super) fn reject_slice_zero_flags(
    selection: i32,
    (strict, export_statistics): (bool, bool),
) -> Result<(), CliFailure> {
    if selection != 0 {
        return Ok(());
    }
    let flag = [
        (strict, "--strict"),
        (export_statistics, "--export-statistics"),
    ]
    .into_iter()
    .find_map(|(present, flag)| present.then_some(flag));
    let Some(flag) = flag else {
        return Ok(());
    };
    Err(io::Error::new(
        io::ErrorKind::InvalidInput,
        format!("{flag} is not supported with --slice 0 for a saved project"),
    )
    .into())
}

pub(super) fn reject_saved_stl_flags(
    (clone_objects, load_filament_ids): (&[i32], &[i32]),
    diagnostics: &mut DiagnosticLog,
    output: &Path,
) -> Result<(), CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    if clone_objects.is_empty() && load_filament_ids.is_empty() {
        return Ok(());
    }
    diagnostics.error(format_args!(
        "can not load 3mf when set loaded_filament_ids or clone_objects"
    ));
    Err(CliFailure::invalid_parameters(
        #[cfg(target_os = "linux")]
        output,
        String::new(),
    ))
}

pub(super) fn project_load(
    error: SliceError,
    (input, output): (&Path, &Path),
    selected_plate: u32,
) -> CliFailure {
    #[cfg(not(target_os = "linux"))]
    let _ = selected_plate;
    CliFailure::positional_project_load_error(
        error,
        input,
        output,
        #[cfg(target_os = "linux")]
        selected_plate,
    )
}
