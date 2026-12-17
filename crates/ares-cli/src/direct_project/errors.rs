use std::path::Path;

use ares_core::SliceError;

use crate::failure::CliFailure;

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
