//! `--load-settings`/`--load-filaments` composition — the single upstream
//! merge shared with the catalog/profile-entry path.
//!
//! Upstream boundary: per-file validation and the machine/process/filament
//! loops live in the `load_config_file` lambda and its callers
//! (`OrcaSlicer.cpp:2205-2452`); typed files without inherits bypass preset
//! resolution at `:2121-2123`. The merge itself is `update_full_config`
//! and the filament resize/`set_at` contract (`:2826-3337`), which
//! `Catalog::compose` already ports. This module only ingests the CLI
//! preset files as user-scope documents and selects them by name — no
//! second composition exists.

mod downward;
mod metadata;
mod preset_names;
mod sanitize;
pub(crate) use downward::resolve_cli_preset;
pub use sanitize::{PresetDocumentError, SanitizedPresetDocument, sanitize_preset_document};
mod vendor;
pub use vendor::{PresetVendorMiss, ProjectPresetLookup};
mod project;
pub(crate) use project::{project_for_3mf_export, project_for_3mf_export_with_plate};

use self::preset_names::load_settings_preset_names;
use super::catalog::{Catalog, ComposedSelection, LoadedPresetSources, ProfileDocument};
use super::{ProfileKind, ProfileSelection};
use crate::{
    InputFormat, PresetAdmissionError, PresetAdmissionReason, SliceError,
    profiles::{SourceIdentity, project_selection::cli_different_settings},
    project::raw_settings::ProjectSettingsRaw,
};

/// One `--load-settings`/`--load-filaments` list entry: the file label
/// (path, for upstream error text) and its JSON text. An empty JSON
/// marks an empty list slot.
#[derive(Clone, Copy, Debug)]
pub struct LoadSettingsFile<'a> {
    pub label: &'a str,
    pub json: &'a str,
    pub source_identity: Option<&'a SourceIdentity>,
}

impl LoadSettingsFile<'_> {
    /// The file's `type`, or the one its collection resolves (`OrcaSlicer.cpp:2233-2241`).
    pub fn config_type(&self, sources: &LoadedPresetSources) -> Result<String, SliceError> {
        parse_file(self, Some(sources)).map(|(kind, _)| kind)
    }
}

/// The parsed halves of one list, preserving upstream ordering
/// (`OrcaSlicer.cpp:1344,:1352` read each list once, `;`-separated).
#[derive(Clone, Copy)]
pub struct LoadSettingsRequest<'a> {
    pub loaded_sources: Option<&'a LoadedPresetSources>,
    pub settings: &'a [LoadSettingsFile<'a>],
    pub filaments: &'a [LoadSettingsFile<'a>],
    pub overrides: &'a crate::ConfigOverrides,
}

fn invalid(message: String) -> SliceError {
    SliceError::InvalidInput(message)
}

/// `OrcaSlicer.cpp:2307`: a loaded machine config creates an empty
/// `printer_model` when the file omits it, so the machine overlay clears the
/// embedded project's model.
pub(super) fn ensure_machine_printer_model(document: &mut ProfileDocument) {
    document
        .fields
        .entry("printer_model".to_owned())
        .or_insert_with(|| crate::project::raw_settings::RawConfigValue::Text(String::new()));
}

/// Parses and validates one preset file exactly like the `load_config_file`
/// lambda (`OrcaSlicer.cpp:2205-2260`): `from` must be `system|User|user`
/// and `type` must be a known kind. A file without `type` keeps an empty
/// `document.kind` beside the type found in `sources`.
fn parse_file(
    file: &LoadSettingsFile<'_>,
    sources: Option<&LoadedPresetSources>,
) -> Result<(String, ProfileDocument), SliceError> {
    let (kind, document, _) = parse_file_typed(file, sources)?;
    Ok((kind, document))
}

pub(super) fn parse_file_typed(
    file: &LoadSettingsFile<'_>,
    sources: Option<&LoadedPresetSources>,
) -> Result<(String, ProfileDocument, bool), SliceError> {
    let preset_error = |error: String| {
        SliceError::InvalidPresetFile(crate::PresetFileFailure::Message(format!(
            "Loading setting file \"{}\" failed: {error}",
            file.label
        )))
    };
    let sanitized = sanitize::sanitize_preset_document(file.json).map_err(|error| match error {
        PresetDocumentError::Document(reason) => preset_error(reason.trim().replace("\n - ", ": ")),
        PresetDocumentError::OptionValue(reason) => SliceError::InvalidPresetFile(
            crate::PresetFileFailure::PresetOption(crate::PresetOptionFailure {
                key: String::new(),
                file: file.label.to_owned(),
                error: crate::options::LexicalError::Invalid(reason),
            }),
        ),
    })?;
    let raw_fields: crate::project::raw_settings::RawConfigValue =
        super::parse_single_json(&sanitized.json)
            .map_err(|error| preset_error(error.to_string()))?;
    let fields =
        serde_json::to_value(&raw_fields).map_err(|error| preset_error(error.to_string()))?;
    let (mut document, typed) =
        match metadata::parse_fields(fields).map_err(|error| preset_error(error.to_string()))? {
            metadata::ParsedPreset::Document(document, typed) => (document, typed),
            metadata::ParsedPreset::UnsupportedFrom(from) => {
                return Err(SliceError::UnsupportedPresetSource {
                    file: file.label.to_owned(),
                    from,
                });
            }
            metadata::ParsedPreset::InvalidName => {
                return Err(SliceError::InvalidPresetFile(
                    crate::PresetFileFailure::NoMessage,
                ));
            }
        };
    document.legacy_normalized = true;
    if !typed {
        let system = super::catalog::document_text(&document, "from") == "system";
        let kind = sources
            .zip(file.source_identity)
            .ok_or(PresetAdmissionReason::TypeUnresolved)
            .and_then(|(sources, identity)| sources.file_kind(system, identity))
            .map_err(|reason| {
                SliceError::PresetAdmission(PresetAdmissionError {
                    kind: String::new(),
                    source: file.label.to_owned(),
                    reason,
                })
            })?;
        return Ok((kind.to_owned(), document, false));
    }
    if !matches!(document.kind.as_str(), "machine" | "process" | "filament") {
        let message = if document.inherits.as_deref().is_none_or(str::is_empty) {
            format!(
                "operator(): unknown config type {} of file {} in load-settings",
                document.kind, file.label
            )
        } else {
            format!(
                "operator(): can not resolve preset {}: Unsupported preset type: {}",
                file.label, document.kind
            )
        };
        let failure = if document.inherits.as_deref().is_none_or(str::is_empty) {
            crate::PresetFileFailure::NoNewline(message)
        } else {
            crate::PresetFileFailure::Message(message)
        };
        return Err(SliceError::InvalidPresetFile(failure));
    }
    Ok((document.kind.clone(), document, true))
}

/// Admit resolved presets for STL export without requiring a slicing selection.
pub fn validate_stl_export_presets(request: &LoadSettingsRequest<'_>) -> Result<(), SliceError> {
    let catalog = loaded_catalog(request)?;
    // PresetBundle.cpp:581–605 retains the parent name even after admission.
    load_settings_preset_names(request, &catalog, false)?;
    for file in request
        .filaments
        .iter()
        .filter(|file| !file.label.is_empty())
    {
        let (kind, document) = parse_file(file, request.loaded_sources)?;
        if kind != "filament" {
            return Err(invalid("expected a filament preset".to_owned()));
        }
        catalog.admit_document(
            ProfileKind::Filament,
            document,
            file.label,
            file.source_identity,
        )?;
    }
    Ok(())
}

type ComposedLoad = (ComposedSelection, Vec<usize>, Vec<String>, Vec<String>);

pub(crate) fn compose_project_load_settings(
    (format, input, embedded_raw): (InputFormat, &[u8], Option<&ProjectSettingsRaw>),
    request: &LoadSettingsRequest<'_>,
    stl_slice_overlay: bool,
) -> Result<
    (
        ComposedSelection,
        crate::project_slice::compatibility::LoadedPresetNames,
    ),
    SliceError,
> {
    let catalog = loaded_catalog(request)?;
    // Binary STL can be Unknown to the signature probe; the profile loader
    // sends every non-3MF input through STL parsing before adjudication.
    let direct_stl = format != InputFormat::ThreeMf;
    let mut names = load_settings_preset_names(request, &catalog, direct_stl)?;
    names.embedded = project::retained_config((format, input, embedded_raw), request)?;
    let sparse = direct_stl && request.filaments.iter().any(|file| file.label.is_empty());
    let (mut composed, loaded_indices, filament_different, loaded_filament_names) =
        compose_with_project(
            request,
            names.embedded.as_ref(),
            catalog,
            (direct_stl, sparse, stl_slice_overlay),
        )?;
    names.filament_different = filament_different;
    names.loaded_filament_names = loaded_filament_names;
    if format == InputFormat::ThreeMf {
        project::decode_filament_string_vectors(&mut composed.filament_raws)?;
    }
    if loaded_indices.iter().copied().ne(0..loaded_indices.len()) {
        names.filament_indices = loaded_indices;
    }
    Ok((composed, names))
}

fn loaded_catalog(request: &LoadSettingsRequest<'_>) -> Result<Catalog, SliceError> {
    let mut catalog = Catalog::empty();
    catalog.enable_direct_imports();
    if let Some(sources) = request.loaded_sources {
        let requested: Vec<&SourceIdentity> = request
            .settings
            .iter()
            .chain(request.filaments)
            .filter_map(|file| file.source_identity)
            .collect();
        sources.populate_for(&mut catalog, &requested)?;
    }
    Ok(catalog)
}

fn compose_with_project(
    request: &LoadSettingsRequest<'_>,
    embedded: Option<&crate::project::raw_settings::ProjectSettingsRaw>,
    mut catalog: Catalog,
    (direct_stl, sparse, stl_slice_overlay): (bool, bool, bool),
) -> Result<ComposedLoad, SliceError> {
    let mut machine: Option<String> = None;
    let mut process: Option<String> = None;
    let mut flattened = true;
    for file in request.settings {
        let (kind, document) = parse_file(file, request.loaded_sources)?;
        let profile_kind = ProfileKind::parse(&kind)?;
        if profile_kind != ProfileKind::Filament {
            flattened &=
                !document.kind.is_empty() && document.inherits.as_deref().is_none_or(str::is_empty);
        }
        let (mut document, _) =
            catalog.admit_document(profile_kind, document, file.label, file.source_identity)?;
        match kind.as_str() {
            "machine" => {
                if machine.is_some() {
                    return Err(SliceError::InvalidPresetFile(
                        crate::PresetFileFailure::Message(format!(
                            "duplicate machine config file: {}",
                            file.label
                        )),
                    ));
                }
                if document.name.is_empty() {
                    continue;
                }
                ensure_machine_printer_model(&mut document);
                machine = Some(document.name.clone());
                catalog.push_import_with_identity(document, file.source_identity, file.label)?;
            }
            "process" => {
                if process.is_some() {
                    return Err(SliceError::InvalidPresetFile(
                        crate::PresetFileFailure::Message(format!(
                            "duplicate process config file: {}",
                            file.label
                        )),
                    ));
                }
                if document.name.is_empty() {
                    continue;
                }
                process = Some(document.name.clone());
                catalog.push_import_with_identity(document, file.source_identity, file.label)?;
            }
            // A filament-typed file inside `--load-settings` validates but
            // merges nothing in the upstream loop (`:2025-2106` has no
            // filament assignment; only `--load-filaments` slots merge).
            _ => {}
        }
    }
    let mut filament_slots = Vec::new();
    let mut authored_ids = Vec::new();
    let mut loaded_indices = Vec::new();
    let mut filament_different = Vec::new();
    let mut loaded_filament_names = Vec::new();
    for (slot, file) in request.filaments.iter().enumerate() {
        if file.json.is_empty() {
            continue;
        }
        let (kind, document) = parse_file(file, request.loaded_sources)?;
        if kind != "filament" {
            return Err(invalid(format!(
                "CLI::run: unknown config type {kind} of file {} in load-filaments",
                file.label
            )));
        }
        loaded_filament_names.push(document.name.clone());
        // OrcaSlicer.cpp:2238–2255,3616–3622 takes the ID from the explicit file.
        authored_ids.push(super::catalog::document_text(&document, "filament_id"));
        let (document, parent) = catalog.admit_document(
            ProfileKind::Filament,
            document,
            file.label,
            file.source_identity,
        )?;
        filament_different.push(
            parent
                .map(|parent| cli_different_settings(&document.fields, parent))
                .transpose()?
                .unwrap_or_default(),
        );
        filament_slots.push(catalog.push_filament_slot(
            document,
            slot,
            file.source_identity,
            file.label,
        )?);
        loaded_indices.push(slot);
    }
    let overlay = stl_slice_overlay && flattened && machine.is_some() && process.is_some();
    let selection = match embedded {
        Some(_) => ProfileSelection::for_project_without_filaments(process, machine)?,
        None if direct_stl && request.filaments.is_empty() => {
            ProfileSelection::for_cli_stl_without_filaments(process, machine)
        }
        None => ProfileSelection::new_partial(process, machine, filament_slots)?,
    };
    let sparse = embedded.is_none() && sparse && loaded_indices.len() < request.filaments.len();
    let mut composed = if sparse {
        catalog.compose_cli_stl(
            &selection,
            Some((request.filaments.len(), &loaded_indices)),
            overlay,
        )?
    } else if direct_stl && embedded.is_none() {
        catalog.compose_cli_stl(&selection, None, overlay)?
    } else {
        catalog.compose(&selection)?
    };
    let ids = &mut composed.profile.settings.project.gcode.filament_ids.0;
    for (index, (slot, authored)) in loaded_indices.iter().zip(authored_ids).enumerate() {
        ids[if sparse { *slot } else { index }] = authored;
    }
    Ok((
        composed,
        loaded_indices,
        filament_different,
        loaded_filament_names,
    ))
}
