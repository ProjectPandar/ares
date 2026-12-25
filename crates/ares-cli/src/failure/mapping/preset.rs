use super::super::CliFailure;
use ares_core::{PresetFileFailure, SliceError};
use std::path::Path;

pub(super) fn invalid_preset_file(_output: &Path, failure: PresetFileFailure) -> CliFailure {
    let refusal = matches!(
        &failure,
        PresetFileFailure::PresetOption(option) if option.is_refusal()
    );
    if refusal {
        return CliFailure::Legacy(Box::new(SliceError::InvalidPresetFile(failure)));
    }
    CliFailure::config_file_error(
        #[cfg(target_os = "linux")]
        _output,
        match failure {
            PresetFileFailure::Message(message) => format!("{message}\n"),
            // The Native-argv readers log this reason and stop before the core reads the file.
            PresetFileFailure::Logged(reason) => format!("Error: {reason}\n"),
            PresetFileFailure::NoMessage | PresetFileFailure::PresetOption(_) => String::new(),
            PresetFileFailure::NoNewline(message) => message.clone(),
        },
    )
}
