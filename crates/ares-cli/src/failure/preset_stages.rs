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
            | SliceError::MachineSwitchDefaultProcess { .. }
            | SliceError::FilamentSupportCount { .. }
            | SliceError::FilamentSupportPaletteMismatch { .. }
            | SliceError::InvalidPrinterTechnology
    )
}

pub(super) fn machine_switch_default_process(profile: &str, output: &Path) -> CliFailure {
    if profile.is_empty() {
        return CliFailure::downward_config(output);
    }
    let path = match crate::installed_resources::resolve(None) {
        Ok(resources) => resources
            .join("profiles/BBL/process_full")
            .join(format!("{profile}.json")),
        Err(_) => std::path::PathBuf::from(format!("profiles/BBL/process_full/{profile}.json")),
    };
    if !path.exists() {
        return CliFailure::downward_missing(&path, output);
    }
    CliFailure::Legacy(Box::new(SliceError::UnsupportedProjectFeature(format!(
        "machine-switch default process variant rewrite (`{profile}`) is deferred"
    ))))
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
