use std::path::Path;

use super::DiagnosticLog;

impl DiagnosticLog {
    /// `GCode.cpp:2905-2910`: create the immediate output parent only when
    /// the slicing failure occurred after export began. A failed
    /// `create_directory` replaces the error text with Native's Boost message.
    pub(crate) fn prepare_slicing_output_parent(
        &mut self,
        directory: Option<&Path>,
        error: &mut ares_core::SliceError,
    ) {
        let ares_core::SliceError::Slicing {
            export_started: true,
            message,
            ..
        } = error
        else {
            return;
        };
        let Some(directory) = directory.filter(|path| !path.as_os_str().is_empty()) else {
            return;
        };
        if let Err(error) = crate::gcode_file_sink::prepare_parent(Some(directory), Some(self)) {
            let reason = error.to_string();
            let reason = reason.split(" (os error").next().unwrap_or(&reason);
            let code = error.raw_os_error().unwrap_or(0);
            *message = format!(
                "boost::filesystem::create_directory: {reason} [system:{code}]: \"{}\"",
                directory.display()
            );
        }
    }
}
