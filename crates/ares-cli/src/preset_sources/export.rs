use std::{io, path::Path};

use ares_core::{LoadSettingsFile, LoadSettingsRequest, LoadedPresetSources, SliceError};

use super::{ReadPresetFile, as_load_settings_files, read_preset_source, sources_for_slice};
use crate::{
    args::DirectSliceArgs,
    diagnostics::DiagnosticLog,
    failure::{CliFailure, slice_error_to_failure},
};

// OrcaSlicer.cpp:2083–2157 resolves the same files used by the action's preset loop.
pub(crate) struct ExportPresets {
    pub settings: Vec<ReadPresetFile>,
    pub filaments: Vec<ReadPresetFile>,
    pub(crate) sources: LoadedPresetSources,
}

impl ExportPresets {
    pub(crate) fn read(args: &mut DirectSliceArgs, report: &Path) -> Result<Self, CliFailure> {
        Self::load(
            args.datadir.as_deref(),
            args.load_settings.as_deref().unwrap_or_default(),
            args.load_filaments.as_deref().unwrap_or_default(),
            report,
            Some(&mut args.diagnostics),
        )
    }

    pub(crate) fn load(
        datadir: Option<&Path>,
        settings: &[impl AsRef<str>],
        filaments: &[impl AsRef<str>],
        report: &Path,
        mut log: Option<&mut DiagnosticLog>,
    ) -> Result<Self, CliFailure> {
        let settings = read_setting_files(settings, report, log.as_deref_mut())?;
        let filaments = read_filament_setting_files(filaments, report, log)?;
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
/// is `CLI_FILE_NOTFOUND` (`:2206-2209`), and each file is parsed before the next is read
/// (`:2216-2220`).
pub(crate) fn read_setting_files(
    labels: &[impl AsRef<str>],
    report: &Path,
    log: Option<&mut DiagnosticLog>,
) -> Result<Vec<ReadPresetFile>, CliFailure> {
    read_files(labels, report, log, |_, _, _| Ok(()))
}

/// Reads `--load-filaments` files and rejects any explicit non-filament type.
fn read_filament_setting_files(
    labels: &[impl AsRef<str>],
    report: &Path,
    log: Option<&mut DiagnosticLog>,
) -> Result<Vec<ReadPresetFile>, CliFailure> {
    read_files(labels, report, log, |label, json, mut log| {
        check_filament_type(label, json, report, log.as_deref_mut())
    })
}

fn check_filament_type(
    label: &str,
    json: &str,
    report: &Path,
    log: Option<&mut DiagnosticLog>,
) -> Result<(), CliFailure> {
    let Some(kind) = file_config_type(json) else {
        return Ok(());
    };
    if kind == "filament" {
        return Ok(());
    }
    if let Some(log) = log {
        log.unknown_config_type_in_filaments(&kind, label);
    }
    Err(CliFailure::invalid_preset_file(report))
}

/// The `--load-filaments` loop: each file is read like `read_setting_files`, then
/// `OrcaSlicer.cpp:2436-2443` compares its known `printer_technology` with `technology`
/// (adopting it while unknown) before the next file is read.
pub(crate) fn read_filament_files(
    labels: &[impl AsRef<str>],
    report: &Path,
    log: Option<&mut DiagnosticLog>,
    mut technology: Option<u8>,
) -> Result<Vec<ReadPresetFile>, CliFailure> {
    read_files(labels, report, log, |label, json, mut log| {
        check_filament_type(label, json, report, log.as_deref_mut())?;
        let Some(other) = file_technology(json) else {
            return Ok(());
        };
        match *technology.get_or_insert(other) {
            current if current != other => {
                if let Some(log) = log {
                    log.filament_printer_technology(current, label);
                }
                Err(crate::failure::filament_technology_failure(report))
            }
            _ => Ok(()),
        }
    })
}

fn file_config_type(json: &str) -> Option<String> {
    let value = serde_json::from_str::<serde_json::Value>(json).ok()?;
    let object = value.as_object()?;
    object
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("type"))
        .and_then(|(_, value)| value.as_str())
        .map(str::to_owned)
}

fn file_technology(json: &str) -> Option<u8> {
    #[derive(serde::Deserialize)]
    struct Technology {
        printer_technology: Option<serde_json::Value>,
    }
    let value = serde_json::from_str::<Technology>(json)
        .ok()?
        .printer_technology?;
    ares_core::printer_technology_byte(value.as_str()?)
}

fn read_files(
    labels: &[impl AsRef<str>],
    report: &Path,
    mut log: Option<&mut DiagnosticLog>,
    mut check: impl FnMut(&str, &str, Option<&mut DiagnosticLog>) -> Result<(), CliFailure>,
) -> Result<Vec<ReadPresetFile>, CliFailure> {
    let mut files = Vec::with_capacity(labels.len());
    for label in labels {
        let label = label.as_ref();
        let file = ReadPresetFile::read(label).map_err(|err| match err.kind() {
            io::ErrorKind::NotFound => CliFailure::export_failure(
                #[cfg(target_os = "linux")]
                report,
                (-3, "The input files to the slicer are not found."),
                format!("operator(): can not find setting file: {label}\n"),
            ),
            _ => CliFailure::invalid_preset_file(report),
        })?;
        let json = file.json.strip_prefix('\u{feff}').unwrap_or(&file.json);
        if !label.is_empty()
            && let Err(error) = serde_json::from_str::<serde::de::IgnoredAny>(json)
        {
            if let Some(log) = log.as_deref_mut() {
                log.malformed_setting_file(label, &parse_error_reason(json, &error));
            }
            return Err(CliFailure::invalid_preset_file(report));
        }
        check(label, json, log.as_deref_mut())?;
        files.push(file);
    }
    Ok(files)
}

/// nlohmann's `parse_error::what()` for the measured case: input ends where an object key is
/// expected. Other syntax errors keep serde_json's description.
fn parse_error_reason(json: &str, error: &serde_json::Error) -> String {
    let rest = json.trim_end();
    if error.classify() != serde_json::error::Category::Eof
        || !(rest.ends_with(',') || rest.ends_with('{'))
        || !innermost_is_object(rest)
    {
        return error.to_string();
    }
    let line = json.matches('\n').count() + 1;
    let column = json.len() - json.rfind('\n').map_or(0, |at| at + 1) + 1;
    format!(
        "[json.exception.parse_error.101] parse error at line {line}, column {column}: syntax error while parsing object key - unexpected end of input; expected string literal"
    )
}

fn innermost_is_object(json: &str) -> bool {
    let (mut open, mut string, mut escaped) = (Vec::new(), false, false);
    for byte in json.bytes() {
        match (string, escaped, byte) {
            (true, true, _) => escaped = false,
            (true, false, b'\\') => escaped = true,
            (_, _, b'"') => string = !string,
            (false, _, b'{' | b'[') => open.push(byte),
            (false, _, b'}' | b']') => {
                open.pop();
            }
            _ => {}
        }
    }
    !string && open.last() == Some(&b'{')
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
