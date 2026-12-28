use super::{
    LoadSettingsFile, LoadSettingsRequest, LoadedPresetSources, parse_file_typed_for_downward,
};
use crate::{
    SliceError,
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

/// Reads one CLI preset file through the CLI preset loader (`OrcaSlicer.cpp:2205-2275`):
/// inheritance and untyped probing use the same catalog as `--load-settings`,
/// while a typed file without `inherits` keeps its own options. The CLI has
/// already run the preset JSON sanitizer before this boundary.
pub(crate) fn resolve_cli_preset(
    file: &LoadSettingsFile<'_>,
    sources: Option<&LoadedPresetSources>,
) -> Result<ResolvedCliPreset, SliceError> {
    let (kind, document, typed) = parse_file_typed_for_downward(file, sources)?;
    let from = super::super::catalog::document_text(&document, "from");
    let inherits = document
        .inherits
        .as_deref()
        .is_some_and(|value| !value.is_empty());
    let name = document.name.clone();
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
        settings: std::slice::from_ref(file),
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
        "machine" => ProfileSelection::for_cli_stl_without_filaments(None, Some(catalog_name)),
        "process" => ProfileSelection::for_cli_stl_without_filaments(Some(catalog_name), None),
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
