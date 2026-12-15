use std::{fs, path::Path};

use ares_core::{
    LoadSettingsFile, LoadSettingsRequest, SliceError, UpwardMachineInput, UpwardMachineSource,
};

use crate::{CliFailure, diagnostics::DiagnosticLog};

pub(super) struct ValidatedPresets<'a> {
    settings: Vec<(&'a str, String)>,
    filaments: Vec<(&'a str, String)>,
}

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

pub(super) fn validate_presets<'a>(
    settings: &[&'a str],
    filaments: &[&'a str],
    report: &Path,
) -> Result<ValidatedPresets<'a>, CliFailure> {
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

    let settings = settings
        .iter()
        .copied()
        .map(|label| read(label).map(|json| (label, json)))
        .collect::<Result<Vec<_>, _>>()?;
    // Vendor lookup needs the original slot numbers, including gaps in --load-filaments.
    let filaments = filaments
        .iter()
        .copied()
        .map(|label| {
            let json = if label.is_empty() {
                String::new()
            } else {
                read(label)?
            };
            Ok((label, json))
        })
        .collect::<Result<Vec<_>, CliFailure>>()?;
    let mut supplied = preset_files(&filaments);
    supplied.retain(|file| !file.label.is_empty());
    ares_core::validate_stl_export_presets(&LoadSettingsRequest {
        loaded_sources: None,
        settings: &preset_files(&settings),
        filaments: &supplied,
    })
    .map_err(|err| {
        invalid(match err {
            SliceError::InvalidInput(detail) if detail.starts_with("duplicate ") => {
                format!("{detail}\n")
            }
            _ => String::new(),
        })
    })?;
    Ok(ValidatedPresets {
        settings,
        filaments,
    })
}

impl ValidatedPresets<'_> {
    pub(super) fn saved_diagnostics(
        &self,
        input: &[u8],
        diagnostics: &mut DiagnosticLog,
    ) -> Result<Vec<String>, CliFailure> {
        let Some(source) =
            UpwardMachineSource::from_project(input).map_err(std::io::Error::other)?
        else {
            return Ok(Vec::new());
        };
        let resources = crate::installed_resources::resolve(None)?;
        diagnostics.startup_version();
        diagnostics.project_vendors(
            Some(&source),
            (
                &preset_files(&self.settings),
                &preset_files(&self.filaments),
            ),
            (None, None),
            Some(&resources),
        );
        let machine = crate::compatible_machine::read_machine_full(Some(&source), &resources)?;
        Ok(source
            .select(UpwardMachineInput::FetchOriginal(machine.as_deref()))
            .map_err(std::io::Error::other)?)
    }
}
