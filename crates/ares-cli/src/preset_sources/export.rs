use std::{io, path::Path};

use ares_core::{
    ConfigOverrides, LoadSettingsFile, LoadSettingsRequest, LoadedPresetSources, SliceError,
};

use super::{ReadPresetFile, as_load_settings_files, read_preset_source, resolve::PresetResolver};
use crate::{
    args::DirectSliceArgs,
    diagnostics::DiagnosticLog,
    failure::{CliFailure, slice_error_to_failure},
};

pub(crate) struct PresetReadContext<'a> {
    pub(crate) report: &'a Path,
    pub(crate) log: Option<&'a mut DiagnosticLog>,
    pub(crate) warnings: Option<&'a mut crate::PositionalWarnings>,
    resolver: PresetResolver<'a>,
}

impl<'a> PresetReadContext<'a> {
    pub(crate) fn new(
        datadir: Option<&'a Path>,
        report: &'a Path,
        log: Option<&'a mut DiagnosticLog>,
        warnings: Option<&'a mut crate::PositionalWarnings>,
    ) -> Self {
        Self {
            report,
            log,
            warnings,
            resolver: PresetResolver::new(datadir),
        }
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn with_plate(mut self, plate: u32) -> Self {
        self.resolver = self.resolver.with_plate(plate);
        self
    }

    pub(crate) fn into_sources(self) -> LoadedPresetSources {
        self.resolver.into_sources()
    }
}

// OrcaSlicer.cpp:2083–2157 resolves the same files used by the action's preset loop.
pub(crate) struct ExportPresets {
    pub settings: Vec<ReadPresetFile>,
    pub filaments: Vec<ReadPresetFile>,
    pub(crate) sources: LoadedPresetSources,
}

impl ExportPresets {
    pub(crate) fn load(
        _datadir: Option<&Path>,
        settings: &[impl AsRef<str>],
        filaments: &[impl AsRef<str>],
        ctx: &mut PresetReadContext<'_>,
    ) -> Result<Self, CliFailure> {
        let settings = read_setting_files(settings, ctx)?;
        let mut technology = None;
        let filaments = read_filament_files(filaments, &mut technology, ctx)?;
        let sources = ctx.resolver.take_sources();
        Ok(Self {
            settings,
            filaments,
            sources,
        })
    }

    pub(crate) fn load_stl(
        args: &mut DirectSliceArgs,
        report: &Path,
        warnings: Option<&mut crate::PositionalWarnings>,
    ) -> Result<Self, CliFailure> {
        let settings = args.load_settings.as_deref().unwrap_or_default();
        let filaments = args.load_filaments.as_deref().unwrap_or_default();
        let mut ctx = PresetReadContext::new(
            args.datadir.as_deref(),
            report,
            Some(&mut args.diagnostics),
            warnings,
        );
        let (settings, filaments) =
            read_stl_preset_files(settings, filaments, &mut args.print_overrides, &mut ctx)?;
        Ok(Self {
            settings,
            filaments,
            sources: ctx.into_sources(),
        })
    }

    pub(crate) fn load_stl_files(
        _datadir: Option<&Path>,
        settings: &[impl AsRef<str>],
        filaments: &[impl AsRef<str>],
        overrides: &mut ConfigOverrides,
        ctx: &mut PresetReadContext<'_>,
    ) -> Result<Self, CliFailure> {
        let (settings, filaments) = read_stl_preset_files(settings, filaments, overrides, ctx)?;
        let sources = ctx.resolver.take_sources();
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
        overrides: &'a ares_core::ConfigOverrides,
    ) -> LoadSettingsRequest<'a> {
        LoadSettingsRequest {
            loaded_sources: Some(&self.sources),
            settings,
            filaments,
            overrides,
        }
    }

    pub(crate) fn validate(&self, report: &Path) -> Result<(), CliFailure> {
        let settings = as_load_settings_files(&self.settings);
        let filaments = as_load_settings_files(&self.filaments);
        let overrides = ares_core::ConfigOverrides::default();
        ares_core::validate_stl_export_presets(&self.request(&settings, &filaments, &overrides))
            .map_err(|err| match err {
                SliceError::PresetAdmission(_) | SliceError::UnsupportedPresetSource { .. } => {
                    slice_error_to_failure(
                        err,
                        report,
                        #[cfg(target_os = "linux")]
                        0,
                    )
                }
                SliceError::InvalidInput(detail) if detail.starts_with("duplicate ") => {
                    CliFailure::invalid_preset_file(report).with_stderr(format!("{detail}\n"))
                }
                _ => CliFailure::invalid_preset_file(report),
            })
    }
}

impl ReadPresetFile {
    pub(crate) fn read(label: &str) -> io::Result<Self> {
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
    ctx: &mut PresetReadContext<'_>,
) -> Result<Vec<ReadPresetFile>, CliFailure> {
    read_files(labels, ctx, |_, _, _, _| Ok(()))
}

/// Reads `--load-filaments` files and rejects any explicit or resolved non-filament type.
fn check_filament_type(
    label: &str,
    json: &str,
    resolved_kind: Option<&str>,
    ctx: &mut PresetReadContext<'_>,
) -> Result<(), CliFailure> {
    let explicit = file_config_type(json);
    let Some(kind) = resolved_kind.or(explicit.as_deref()) else {
        return Ok(());
    };
    if kind == "filament" {
        return Ok(());
    }
    if super::typed_user_inherited(json) {
        return Err(super::user_preset_not_found(
            #[cfg(target_os = "linux")]
            ctx.report,
            label,
        ));
    }
    if let Some(log) = ctx.log.as_deref_mut() {
        log.unknown_config_type_in_filaments(kind, label);
    }
    Err(CliFailure::invalid_preset_file(ctx.report))
}

/// The `--load-filaments` loop: each file is read like `read_setting_files`, then
/// `OrcaSlicer.cpp:2436-2443` compares its known `printer_technology` with `technology`
/// (adopting it while unknown) before the next file is read.
pub(crate) fn read_filament_files(
    labels: &[impl AsRef<str>],
    technology: &mut Option<u8>,
    ctx: &mut PresetReadContext<'_>,
) -> Result<Vec<ReadPresetFile>, CliFailure> {
    read_files(labels, ctx, |label, json, resolved_kind, ctx| {
        check_filament_type(label, json, resolved_kind, ctx)?;
        let Some(other) = file_technology(json) else {
            return Ok(());
        };
        match *technology.get_or_insert(other) {
            current if current != other => {
                if let Some(log) = ctx.log.as_deref_mut() {
                    log.filament_printer_technology(current, label);
                }
                Err(crate::failure::filament_technology_failure(ctx.report))
            }
            _ => Ok(()),
        }
    })
}

/// STL input: reads `--load-settings`, then the `--load-filaments` loop from the CLI value.
/// `OrcaSlicer.cpp:4035-4036,4246` then write the state (FFF when nothing names one) over the
/// presets' own `printer_technology`. When the state and every settings file already say FFF the
/// write changes nothing, so the override set is left as it is.
pub(crate) fn read_stl_preset_files(
    settings: &[impl AsRef<str>],
    filament_labels: &[impl AsRef<str>],
    overrides: &mut ConfigOverrides,
    ctx: &mut PresetReadContext<'_>,
) -> Result<(Vec<ReadPresetFile>, Vec<ReadPresetFile>), CliFailure> {
    let settings_files = read_setting_files(settings, ctx)?;
    let cli = ares_core::cli_printer_technology(overrides);
    let mut technology = cli;
    let filaments = read_filament_files(filament_labels, &mut technology, ctx)?;
    let state = technology.unwrap_or(0);
    let presets_fff = settings_files
        .iter()
        .all(|file| file_technology(&file.json).is_none_or(|other| other == 0));
    if cli.is_none() && (state != 0 || !presets_fff) {
        *overrides = std::mem::take(overrides).with_printer_technology(state);
    }
    Ok((settings_files, filaments))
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
    let json = json.strip_prefix('\u{feff}').unwrap_or(json);
    #[derive(serde::Deserialize)]
    struct Technology {
        printer_technology: Option<serde_json::Value>,
    }
    let value = serde_json::from_str::<Technology>(json)
        .ok()?
        .printer_technology?;
    ares_core::printer_technology_byte(value.as_str()?)
}

fn sanitize_read_file(
    label: &str,
    file: &mut ReadPresetFile,
    json: &str,
    ctx: &mut PresetReadContext<'_>,
) -> Result<Vec<ares_core::ConfigSubstitution>, CliFailure> {
    if label.is_empty() {
        return Ok(Vec::new());
    }
    let sanitized = match ares_core::sanitize_preset_document(json) {
        Ok(sanitized) => sanitized,
        Err(error) => {
            if let Some(log) = ctx.log.as_deref_mut()
                && !log.preset_files_reported()
            {
                log.preset_generic_error(label, &error.to_string());
            }
            return Err(CliFailure::invalid_preset_file(ctx.report));
        }
    };
    if let Some(log) = ctx.log.as_deref_mut()
        && !log.preset_files_reported()
    {
        for key in sanitized.invalid_json_types {
            log.preset_invalid_json_type(label, &key);
        }
        if let Some(key) = sanitized.invalid_json_array {
            log.preset_invalid_json_array(label, &key);
        }
    }
    if !sanitized.root_non_object {
        file.json = sanitized.json;
    }
    Ok(sanitized.substitutions)
}

fn read_files(
    labels: &[impl AsRef<str>],
    ctx: &mut PresetReadContext<'_>,
    mut check: impl FnMut(
        &str,
        &str,
        Option<&str>,
        &mut PresetReadContext<'_>,
    ) -> Result<(), CliFailure>,
) -> Result<Vec<ReadPresetFile>, CliFailure> {
    let mut files = Vec::with_capacity(labels.len());
    for label in labels {
        let label = label.as_ref();
        let mut file = ReadPresetFile::read(label).map_err(|err| match err.kind() {
            io::ErrorKind::NotFound => CliFailure::export_failure(
                #[cfg(target_os = "linux")]
                ctx.report,
                (-3, "The input files to the slicer are not found."),
                format!("operator(): can not find setting file: {label}\n"),
            ),
            _ => CliFailure::invalid_preset_file(ctx.report),
        })?;
        let json = file
            .json
            .strip_prefix('\u{feff}')
            .unwrap_or(&file.json)
            .to_owned();
        if !label.is_empty()
            && let Err(error) = ares_core::parse_preset_json(&json)
        {
            if let Some(log) = ctx.log.as_deref_mut()
                && !log.preset_files_reported()
            {
                log.malformed_setting_file(label, &parse_error_reason(&json, &error));
            }
            return Err(CliFailure::invalid_preset_file(ctx.report));
        }
        let substitutions = sanitize_read_file(label, &mut file, &json, ctx)?;
        // `OrcaSlicer.cpp:2238-2264`: resolve_preset runs before cli_report_config_substitutions.
        let resolved_kind = ctx
            .resolver
            .resolve_file(file.as_load_settings_file(), ctx.report)?;
        if !substitutions.is_empty()
            && let Some(warnings) = ctx.warnings.as_deref_mut()
        {
            warnings.record_preset(label, ctx.report, &substitutions);
        }
        check(label, &file.json, resolved_kind.as_deref(), ctx)?;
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
