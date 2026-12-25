use std::path::Path;

use ares_core::SliceError;

use crate::{diagnostics::DiagnosticLog, failure::CliFailure};

pub(crate) fn reject_saved_stl_flags(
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
    if matches!(error, SliceError::EmptySelectedPlate) {
        return CliFailure::empty_selected_import(input, output, error);
    }
    CliFailure::positional_project_load_error(
        error,
        input,
        output,
        #[cfg(target_os = "linux")]
        selected_plate,
    )
}
