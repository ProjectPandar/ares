use std::{io, path::Path};

use ares_core::{LoadedPresetSources, NativeRefreshFile, SliceError};

use crate::{diagnostics::DiagnosticLog, failure::CliFailure, preset_sources::ReadPresetFile};

use super::{RefreshInputs, config_error, parse};

#[derive(Default)]
pub(super) struct RefreshSources {
    system: Option<LoadedPresetSources>,
    user: Option<LoadedPresetSources>,
}

impl RefreshSources {
    /// Reads, parses, and resolves one explicit refresh file before the caller
    /// checks its type and name, matching `load_config_file` (`OrcaSlicer.cpp:2204-2275`).
    /// Vendor/user collections are loaded on first use and reused like Native's
    /// cached preset resolvers.
    pub(super) fn load_explicit_refresh(
        &mut self,
        inputs: &RefreshInputs<'_>,
        label: &str,
    ) -> Result<NativeRefreshFile, CliFailure> {
        let read = ReadPresetFile::read(label).map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => missing_setting_file(inputs, label),
            _ => config_error(
                inputs,
                format!("Loading setting file \"{label}\" failed: {error}"),
            ),
        })?;
        let direct = parse(inputs, read.json.as_bytes(), Path::new(label))?;
        if direct.inherits().is_empty() {
            return Ok(direct);
        }
        let cache = if direct.from_system() {
            &mut self.system
        } else {
            &mut self.user
        };
        if let Some(sources) = cache.as_ref() {
            match sources.resolve_native_refresh_file(&direct, read.source_identity.as_ref(), label)
            {
                Ok(file) => return Ok(file),
                Err(SliceError::PresetAdmission(error))
                    if direct.from_system()
                        && matches!(error.reason, ares_core::PresetAdmissionReason::NotFound) => {}
                Err(error) => return Err(preset_failure(inputs, error)),
            }
        }
        let sources = crate::preset_sources::load(
            inputs.datadir,
            std::iter::once(read.as_load_settings_file()),
        )
        .map_err(|error| config_error(inputs, error.to_string()))?;
        let file = sources
            .resolve_native_refresh_file(&direct, read.source_identity.as_ref(), label)
            .map_err(|error| preset_failure(inputs, error))?;
        *cache = Some(sources);
        Ok(file)
    }
}

fn missing_setting_file(inputs: &RefreshInputs<'_>, label: &str) -> CliFailure {
    #[cfg(target_os = "linux")]
    let output = inputs.output;
    #[cfg(not(target_os = "linux"))]
    let output = {
        let _ = inputs;
        Path::new("")
    };
    CliFailure::downward_missing(Path::new(label), output)
}

fn preset_failure(inputs: &RefreshInputs<'_>, error: SliceError) -> CliFailure {
    #[cfg(target_os = "linux")]
    let output = inputs.output;
    #[cfg(not(target_os = "linux"))]
    let output = {
        let _ = inputs;
        Path::new("")
    };
    crate::failure::slice_error_to_failure(
        error,
        output,
        #[cfg(target_os = "linux")]
        0,
    )
}

pub(super) fn config_error_empty(inputs: &RefreshInputs<'_>) -> CliFailure {
    #[cfg(not(target_os = "linux"))]
    let _ = inputs;
    CliFailure::config_file_error(
        #[cfg(target_os = "linux")]
        inputs.output,
        String::new(),
    )
}

pub(super) fn log_invalid_settings_type(log: Option<&mut DiagnosticLog>, path: &str) {
    if let Some(log) = log {
        log.refresh_invalid_settings_type("filament", path);
    }
}

pub(super) fn log_wrong_name(
    log: Option<&mut DiagnosticLog>,
    kind: &str,
    file: &str,
    current: &str,
) {
    if let Some(log) = log {
        log.refresh_wrong_name(kind, file, current);
    }
}

pub(super) fn invalid_parameters_empty(inputs: &RefreshInputs<'_>) -> CliFailure {
    #[cfg(not(target_os = "linux"))]
    let _ = inputs;
    CliFailure::invalid_parameters(
        #[cfg(target_os = "linux")]
        inputs.output,
        String::new(),
    )
}
