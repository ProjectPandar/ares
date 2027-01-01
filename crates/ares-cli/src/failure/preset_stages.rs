//! Logging and failure mapping shared by the CLI's loaded-preset stages.

use std::path::Path;

use ares_core::SliceError;

use super::{CliFailure, FamilyFailure, slice_error_to_failure};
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

impl CliFailure {
    /// Downward type/from rejection after `load_config_file` succeeded:
    /// upstream records the error text with the zero return code
    /// (`OrcaSlicer.cpp:4745-4750`).
    pub(crate) fn downward_invalid_type(_output: &Path) -> Self {
        Self::Family(Box::new(FamilyFailure {
            return_code: 0,
            #[cfg(target_os = "linux")]
            plate_index: 0,
            #[cfg(target_os = "linux")]
            layer_height: 0.0,
            #[cfg(target_os = "linux")]
            wall_loops: 0,
            #[cfg(target_os = "linux")]
            sparse_infill_density: 0.0,
            #[cfg(target_os = "linux")]
            error_string: "The input preset file is invalid and can not be parsed.".to_owned(),
            upward_machines: Vec::new(),
            downward_machines: Vec::new(),
            #[cfg(target_os = "linux")]
            warnings: Vec::new(),
            #[cfg(target_os = "linux")]
            plate_warning: None,
            #[cfg(target_os = "linux")]
            completed: Vec::new(),
            stderr: String::new(),
            #[cfg(target_os = "linux")]
            output: _output.to_owned(),
        }))
    }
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
        SliceError::InvalidScaleRatio(_) => {
            diagnostics.error(format_args!("Invalid params:{error}"))
        }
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
