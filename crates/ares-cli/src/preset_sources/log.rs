use super::super::diagnostics::DiagnosticLog;
use ares_core::SliceError;

/// Log the Native config-load exception lines with the label carried by the
/// core `PresetOptionFailure`.
pub(crate) fn log_preset_option_failure(error: &SliceError, log: Option<&mut DiagnosticLog>) {
    if let Some(log) = log {
        log.preset_option_failure(error);
    }
}
