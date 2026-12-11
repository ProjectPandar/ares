use std::{io, path::Path};

use crate::failure::{CliFailure, slice_error_to_failure};

pub(crate) fn substitutions(input: &[u8]) -> Vec<ares_core::ConfigSubstitution> {
    ares_core::project_config_substitutions(input).unwrap_or_default()
}

/// Splits one native coStrings CLI value (`"a;b;c"`, `PrintConfig.cpp:10890-10901`).
pub(crate) fn split_native_list(value: &str) -> Vec<&str> {
    value.split(';').collect()
}

pub(crate) fn check_positional_project_version(
    input: &[u8],
    allow_newer_file: bool,
    report_path: &Path,
) -> Result<(), CliFailure> {
    // For routes without a shared project load, leave archive errors to the action's importer.
    if let Err(error @ ares_core::SliceError::FileVersionNotSupported) =
        ares_core::validate_project_version(input, allow_newer_file)
    {
        return Err(slice_error_to_failure(
            error,
            report_path,
            #[cfg(target_os = "linux")]
            0,
        ));
    }
    Ok(())
}

pub(crate) pub(crate) fn input_extension(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
}

pub(crate) pub(crate) fn is_cad_extension(extension: &str) -> bool {
    matches!(extension, "step" | "stp")
}

pub(crate) pub(crate) fn ensure_cad_bytes_match(
    extension: &str,
    bytes: &[u8],
    path: &Path,
    #[cfg(target_os = "linux")] output: &Path,
) -> Result<(), CliFailure> {
    let expected = match extension {
        "step" | "stp" => ares_core::InputFormat::Step,
        _ => return Ok(()),
    };
    if ares_core::InputFormat::detect(bytes) != expected {
        return Err(CliFailure::invalid_stl_input(
            path,
            #[cfg(target_os = "linux")]
            output,
        ));
    }
    Ok(())
}

pub(crate) fn ensure_supported_input(path: &Path) -> Result<(), io::Error> {
    match input_extension(path).as_deref() {
        Some("3mf" | "stl" | "step" | "stp") => Ok(()),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "unsupported input extension: expected .3mf, .stl, .step, or .stp",
        )),
    }
}
