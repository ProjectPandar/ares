use std::{fs, path::Path};

use ares_core::{LoadSettingsFile, LoadSettingsRequest, SliceError};

use crate::CliFailure;

pub(super) fn validate_presets(
    settings: &[&str],
    filaments: &[&str],
    report: &Path,
) -> Result<(), CliFailure> {
    let preset_error = |code, message, stderr| {
        CliFailure::export_failure(
            #[cfg(target_os = "linux")]
            report,
            (code, message),
            stderr,
        )
    };
    #[cfg(not(target_os = "linux"))]
    let _ = report;
    let invalid = |stderr| {
        preset_error(
            -5,
            "The input preset file is invalid and can not be parsed.",
            stderr,
        )
    };
    let read = |label: &str| {
        fs::read_to_string(label).map_err(|err| match err.kind() {
            std::io::ErrorKind::NotFound => preset_error(
                -3,
                "The input files to the slicer are not found.",
                format!("operator(): can not find setting file: {label}\n"),
            ),
            _ => invalid(String::new()),
        })
    };

    let filaments = filaments.iter().copied().filter(|label| !label.is_empty());
    let settings = settings
        .iter()
        .copied()
        .map(|label| read(label).map(|json| (label, json)))
        .collect::<Result<Vec<_>, _>>()?;
    let filaments = filaments
        .map(|label| read(label).map(|json| (label, json)))
        .collect::<Result<Vec<_>, _>>()?;
    fn preset_files<'a>(files: &'a [(&str, String)]) -> Vec<LoadSettingsFile<'a>> {
        files
            .iter()
            .map(|(label, json)| LoadSettingsFile {
                label,
                json,
                source_identity: None,
            })
            .collect()
    }
    ares_core::validate_stl_export_presets(&LoadSettingsRequest {
        loaded_sources: None,
        settings: &preset_files(&settings),
        filaments: &preset_files(&filaments),
    })
    .map_err(|err| {
        invalid(match err {
            SliceError::InvalidInput(detail) if detail.starts_with("duplicate ") => {
                format!("{detail}\n")
            }
            _ => String::new(),
        })
    })
}
