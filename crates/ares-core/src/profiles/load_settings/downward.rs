use super::sanitize::SanitizedPresetDocument;
use super::{LoadSettingsFile, LoadSettingsRequest, LoadedPresetSources, parse_file_typed};
use crate::{
    PresetFileFailure, PresetOptionFailure, SliceError,
    profiles::{ProfileKind, ProfileSelection},
};

/// Result of one CLI `load_config_file`-equivalent read.
pub struct ResolvedCliPreset {
    pub kind: String,
    pub from: String,
    pub name: String,
    pub settings: Option<crate::ProjectSettings>,
    pub has_printable_height: bool,
}

/// Reads one preset file through the CLI preset loader (`OrcaSlicer.cpp:2205-2275`):
/// inheritance and untyped probing use the same catalog as `--load-settings`,
/// while a typed file without `inherits` keeps its own options.
pub(crate) fn resolve_cli_preset(
    file: &LoadSettingsFile<'_>,
    sources: Option<&LoadedPresetSources>,
) -> Result<ResolvedCliPreset, SliceError> {
    let sanitized: SanitizedPresetDocument =
        super::sanitize_preset_document(file.json).map_err(|error| {
            SliceError::InvalidPresetFile(PresetFileFailure::PresetOption(PresetOptionFailure {
                key: String::new(),
                file: file.label.to_owned(),
                error: crate::options::LexicalError::Invalid(error),
            }))
        })?;
    let mut value: serde_json::Value = serde_json::from_str(&sanitized.json).map_err(|error| {
        SliceError::InvalidPresetFile(PresetFileFailure::Message(format!(
            "Loading setting file \"{}\" failed: {error}",
            file.label
        )))
    })?;
    let object = value.as_object_mut().ok_or_else(|| {
        SliceError::InvalidPresetFile(PresetFileFailure::Message(format!(
            "Loading setting file \"{}\" failed: root is not an object",
            file.label
        )))
    })?;
    let declared_name = object
        .get("name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .to_owned();
    if declared_name.is_empty() {
        object.insert(
            "name".to_owned(),
            serde_json::Value::String("__ares_downward_nameless__".to_owned()),
        );
    }
    // `extruder_printable_height` accepts the nullable wire spelling even
    // though the registry defines it as coFloats; a nil value is a NaN height
    // that never lowers the intersection. A finite sentinel keeps the typed
    // builder on the same minimum without changing any real height.
    if let Some(serde_json::Value::Array(items)) = object.get_mut("extruder_printable_height") {
        for item in items {
            if item.as_str() == Some("nil") {
                *item = serde_json::Value::String("1e308".to_owned());
            }
        }
    }
    let patched = serde_json::to_string(&value).map_err(|error| {
        SliceError::InvalidPresetFile(PresetFileFailure::Message(format!(
            "Loading setting file \"{}\" failed: {error}",
            file.label
        )))
    })?;
    let patched_file = LoadSettingsFile {
        label: file.label,
        json: &patched,
        source_identity: file.source_identity,
    };
    let (kind, document, typed) = parse_file_typed(&patched_file, sources)?;
    let from = super::super::catalog::document_text(&document, "from");
    let inherits = document
        .inherits
        .as_deref()
        .is_some_and(|value| !value.is_empty());
    let name = declared_name.clone();
    if kind != "machine" && typed && !inherits {
        return Ok(ResolvedCliPreset {
            kind,
            from,
            name,
            settings: None,
            has_printable_height: false,
        });
    }
    let request = LoadSettingsRequest {
        loaded_sources: sources,
        settings: std::slice::from_ref(&patched_file),
        filaments: &[],
        overrides: &crate::ConfigOverrides::default(),
    };
    let mut catalog = super::loaded_catalog(&request)?;
    let profile_kind = ProfileKind::parse(&kind)?;
    let (document, _) =
        catalog.admit_document(profile_kind, document, file.label, file.source_identity)?;
    let catalog_name = document.name.clone();
    catalog.push_import_with_identity(document, file.source_identity, file.label)?;
    let selection = match kind.as_str() {
        "machine" => ProfileSelection::for_project_without_filaments(None, Some(catalog_name))?,
        "process" => ProfileSelection::for_project_without_filaments(Some(catalog_name), None)?,
        _ => {
            return Ok(ResolvedCliPreset {
                kind,
                from,
                name,
                settings: None,
                has_printable_height: false,
            });
        }
    };
    let composed = catalog.compose(&selection)?;
    let has_printable_height = composed.raw.contains_key("printable_height");
    Ok(ResolvedCliPreset {
        settings: (kind == "machine").then(|| composed.profile.settings().clone()),
        kind,
        from,
        name,
        has_printable_height,
    })
}
