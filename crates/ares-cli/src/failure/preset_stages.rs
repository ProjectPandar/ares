//! Logging and failure mapping shared by the CLI's loaded-preset stages.

use std::path::Path;

use ares_core::SliceError;

use super::{CliFailure, slice_error_to_failure};
use crate::diagnostics::DiagnosticLog;

pub(crate) fn is_preset_stage_error(error: &SliceError) -> bool {
    matches!(
        error,
        SliceError::NewMachineNotSupported { .. }
            | SliceError::ProcessNotCompatible
            | SliceError::FilamentSupportCount { .. }
            | SliceError::FilamentSupportPaletteMismatch { .. }
            | SliceError::InvalidPrinterTechnology
    )
}

pub(crate) fn preset_stage_failure(
    error: SliceError,
    diagnostics: &mut DiagnosticLog,
    report: &Path,
) -> CliFailure {
    match &error {
        SliceError::NewMachineNotSupported {
            printer_name,
            system_name,
        } => diagnostics.new_machine_not_supported(printer_name, system_name),
        SliceError::ProcessNotCompatible => diagnostics.process_not_compatible(),
        SliceError::FilamentSupportCount {
            support_count,
            palette_count,
        }
        | SliceError::FilamentSupportPaletteMismatch {
            support_count,
            palette_count,
        } => diagnostics.filament_support_palette_mismatch(*support_count, *palette_count),
        _ => {}
    }
    slice_error_to_failure(
        error,
        report,
        #[cfg(target_os = "linux")]
        0,
    )
}
