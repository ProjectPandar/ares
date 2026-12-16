use std::{io, path::Path};

use ares_core::{LoadSettingsFile, LoadSettingsRequest, LoadedPresetSources, SliceError};

use super::{ReadPresetFile, as_load_settings_files, read_preset_source, sources_for_slice};
use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slice_error_to_failure},
};

// OrcaSlicer.cpp:2083–2157 resolves the same files used by the action's preset loop.
pub(crate) struct ExportPresets {
    pub settings: Vec<ReadPresetFile>,
    pub filaments: Vec<ReadPresetFile>,
    sources: LoadedPresetSources,
}

impl ExportPresets {
    pub(crate) fn read(args: &DirectSliceArgs, report: &Path) -> Result<Self, CliFailure> {
        Self::load(
            args.datadir.as_deref(),
            args.load_settings.as_deref().unwrap_or_default(),
            args.load_filaments.as_deref().unwrap_or_default(),
            report,
        )
    }

    pub(crate) fn load(
        datadir: Option<&Path>,
        settings: &[impl AsRef<str>],
        filaments: &[impl AsRef<str>],
        report: &Path,
    ) -> Result<Self, CliFailure> {
        let settings = read_setting_files(settings, report)?;
        let filaments = read_setting_files(filaments, report)?;
        let sources = sources_for_slice(
            datadir,
            settings
                .iter()
                .chain(&filaments)
                .map(ReadPresetFile::as_load_settings_file),
            report,
            #[cfg(target_os = "linux")]
            0,
        )?;
        Ok(Self {
            settings,
            filaments,
            sources,
        })
    }

    pub(crate) fn request<'a>(
        &'a self,
        settings: &'a [LoadSettingsFile<'a>],
        filaments: &'a [LoadSettingsFile<'a>],
    ) -> LoadSettingsRequest<'a> {
        LoadSettingsRequest {
            loaded_sources: Some(&self.sources),
            settings,
            filaments,
        }
    }

    pub(crate) fn validate(&self, report: &Path) -> Result<(), CliFailure> {
        let settings = as_load_settings_files(&self.settings);
        let filaments = as_load_settings_files(&self.filaments);
        ares_core::validate_stl_export_presets(&self.request(&settings, &filaments)).map_err(
            |err| match err {
                SliceError::PresetAdmission(_) => slice_error_to_failure(
                    err,
                    report,
                    #[cfg(target_os = "linux")]
                    0,
                ),
                SliceError::InvalidInput(detail) if detail.starts_with("duplicate ") => {
                    CliFailure::invalid_preset_file(report).with_stderr(format!("{detail}\n"))
                }
                _ => CliFailure::invalid_preset_file(report),
            },
        )
    }
}

impl ReadPresetFile {
    pub(super) fn read(label: &str) -> io::Result<Self> {
        let (json, source_identity) = if label.is_empty() {
            (String::new(), None)
        } else {
            let (json, identity) = read_preset_source(Path::new(label))?;
            (json, Some(identity))
        };
        Ok(Self {
            label: label.to_owned(),
            json,
            source_identity,
        })
    }
}

/// `load_config_file` (`OrcaSlicer.cpp:2204-2276`) for the Native-argv readers: a missing file
/// is `CLI_FILE_NOTFOUND` (`:2206-2209`).
pub(crate) fn read_setting_files(
    labels: &[impl AsRef<str>],
    report: &Path,
) -> Result<Vec<ReadPresetFile>, CliFailure> {
    labels
        .iter()
        .map(|label| {
            let label = label.as_ref();
            ReadPresetFile::read(label).map_err(|err| match err.kind() {
                io::ErrorKind::NotFound => CliFailure::export_failure(
                    #[cfg(target_os = "linux")]
                    report,
                    (-3, "The input files to the slicer are not found."),
                    format!("operator(): can not find setting file: {label}\n"),
                ),
                _ => CliFailure::invalid_preset_file(report),
            })
        })
        .collect()
}

pub(super) fn directory_error(label: &str, directory: &Path, error: io::Error) -> String {
    let code = error.raw_os_error().unwrap_or_default();
    let message = error.to_string();
    let description = message.split(" (os error ").next().unwrap_or(&message);
    format!(
        "operator(): can not resolve preset {label}: boost::filesystem::directory_iterator::construct: {description} [system:{code}]: \"{}\"",
        directory.display()
    )
}
