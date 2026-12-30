use std::path::Path;

use ares_core::SlicedPlate;

use crate::{CliFailure, args::ProjectActionArgs};

/// Shared slice-path option bundle threaded through `--slice N --export-3mf` routes.
#[derive(Clone, Copy)]
pub(super) struct ExportSliceOptions<'a> {
    pub(super) actions: &'a ProjectActionArgs,
    pub(super) report: &'a Path,
    pub(super) export_slicedata: Option<&'a Path>,
    pub(super) load_slicedata: Option<&'a Path>,
    pub(super) tab_slicedata: bool,
    pub(super) export_statistics: bool,
    pub(super) min_save: bool,
    pub(super) catalog: Option<&'a ares_core::PresetCatalogHandle>,
    pub(super) model_metadata: &'a [(String, String)],
    pub(super) pipe: &'a crate::progress_pipe::ProgressPipe,
    pub(super) cli_repetitions: i32,
}

/// Shared compatibility reports and completed plate list for `--export-3mf`.
pub(super) struct ExportReports<'a> {
    pub(super) upward: &'a mut Vec<String>,
    pub(super) downward: &'a mut Vec<String>,
    pub(super) completed: &'a mut Vec<(u32, SlicedPlate)>,
    pub(super) warnings: &'a mut crate::PositionalWarnings,
}

/// Read-only success reports passed to Linux `result.json` emission.
#[cfg(target_os = "linux")]
pub(super) struct ExportSuccessReports<'a> {
    pub(super) upward: &'a [String],
    pub(super) downward: &'a [String],
    pub(super) sliced_plate: SlicedPlate,
    pub(super) completed: &'a [(u32, SlicedPlate)],
}

pub(super) fn unsupported_option(output: &Path, option: &str) -> CliFailure {
    CliFailure::project_export(
        output,
        true,
        format!("unsupported 3MF export option {option}"),
    )
}

/// Logs non-plate validation errors from `--export-3mf`; `run_direct` logs preset refusals.
pub(super) fn log_non_plate_error(
    log: &mut crate::diagnostics::DiagnosticLog,
    directory: Option<&Path>,
    plate: u32,
    error: &ares_core::SliceError,
) {
    use ares_core::SliceError;
    if !matches!(
        error,
        SliceError::ProcessNotCompatible
            | SliceError::FilamentSupportCount { .. }
            | SliceError::FilamentSupportPaletteMismatch { .. }
            | SliceError::GroundFacePointMiss
    ) {
        log.project_slice_error(directory, plate, error);
    }
}
