use std::path::Path;

use super::CliFailure;

/// `OrcaSlicer.cpp:2440-2443`: the filament loop's exit, which only logs.
pub(crate) fn filament_technology_failure(_output: &Path) -> CliFailure {
    CliFailure::admission_error(
        #[cfg(target_os = "linux")]
        _output,
        String::new(),
        -7,
        #[cfg(target_os = "linux")]
        0,
        "Unsupported printer technology (not FDM).",
    )
}

/// `OrcaSlicer.cpp:1982-1990` input-file printer-technology comparison.
pub(crate) fn reject_technology_mismatch(
    project: &ares_core::CliPresetProject<'_>,
    overrides: &ares_core::ConfigOverrides,
    input: &Path,
    _output: &Path,
) -> Result<(), CliFailure> {
    let Some(byte) = project.printer_technology_mismatch(overrides) else {
        return Ok(());
    };
    let path = crate::positional_warnings::resolve_input(input);
    let stderr = format!(
        "invalid printer_technology {}, from source file {}\n",
        byte as char,
        path.display()
    );
    Err(CliFailure::admission_error(
        #[cfg(target_os = "linux")]
        _output,
        stderr,
        -7,
        #[cfg(target_os = "linux")]
        0,
        "Unsupported printer technology (not FDM).",
    ))
}
