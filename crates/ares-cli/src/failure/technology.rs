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

/// `OrcaSlicer.cpp:4246,4254-4262` for a run without preset files, where no stage between model
/// loading and the check can exit.
pub(crate) fn technology_without_presets(
    args: &crate::args::DirectSliceArgs,
    output: &Path,
) -> Result<(), CliFailure> {
    let presets = args.load_settings.is_some() || args.load_filaments.is_some();
    match ares_core::cli_printer_technology(&args.print_overrides) {
        Some(technology) if technology != 0 && !presets => Err(super::slice_error_to_failure(
            ares_core::SliceError::InvalidPrinterTechnology,
            output,
            #[cfg(target_os = "linux")]
            0,
        )),
        _ => Ok(()),
    }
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
