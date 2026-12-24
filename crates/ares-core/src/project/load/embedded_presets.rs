//! Project-embedded preset members (`bbs_3mf.cpp:2060-2082,2824-2918,8208-8245`).
use std::collections::BTreeSet;

use super::graph::ModelGraph;
use super::{PackagePath, ProjectArchive};
use crate::SliceError;
use crate::project::domain::{ProjectPreset, ProjectPresetKind};
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

const PREFIXES: [&str; 4] = [
    "metadata/process_settings_",
    "metadata/filament_settings_",
    "metadata/machine_settings_",
    "metadata/print_setting_",
];

/// Whether a ZIP member is a project-embedded preset
/// (`bbs_3mf.cpp:2060-2082`, `boost::algorithm::istarts_with`).
pub(crate) fn is_member(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    PREFIXES.iter().any(|prefix| lower.starts_with(prefix))
}

/// `m_bambuslicer_generator_version` (`bbs_3mf.cpp:4171-4182`).
pub(super) fn generator_version(graph: &ModelGraph) -> Option<String> {
    let root = graph.root();
    root.document
        .metadata
        .iter()
        .rev()
        .find_map(application_version)
        .or_else(|| {
            graph
                .models
                .iter()
                .flat_map(|model| model.document.metadata.iter())
                .filter_map(application_version)
                .next_back()
        })
}

fn application_version(entry: &crate::project::model_xml::ModelMetadata) -> Option<String> {
    if entry.name != "Application" {
        return None;
    }
    let value = entry
        .value
        .strip_prefix("BambuStudio-")
        .or_else(|| entry.value.strip_prefix("OrcaSlicer-"))?;
    crate::project::preset_version::parse(value)
}

pub(super) fn load(
    archive: &mut ProjectArchive<'_>,
    paths: &BTreeSet<PackagePath>,
    generator_version: Option<&str>,
) -> Result<Vec<ProjectPreset>, SliceError> {
    let mut ordered: Vec<_> = paths
        .iter()
        .filter(|path| is_member(path.as_str()))
        .collect();
    ordered.sort_by_key(|path| archive.entry_index(path));
    let mut presets = Vec::new();
    for path in ordered {
        let lower = path.as_str().to_ascii_lowercase();
        // The legacy INI `print_setting_N` members need an INI reader.
        if lower.starts_with("metadata/print_setting_") {
            continue;
        }
        let kind = if lower.starts_with("metadata/process_settings_") {
            ProjectPresetKind::Print
        } else if lower.starts_with("metadata/filament_settings_") {
            ProjectPresetKind::Filament
        } else {
            ProjectPresetKind::Printer
        };
        let bytes = archive.read(path)?;
        if bytes.is_empty() {
            continue;
        }
        let Ok((mut raw, _)) = ProjectSettingsRaw::from_embedded_json(&bytes) else {
            continue;
        };
        let Some(version) = embedded_version(&raw, generator_version) else {
            continue;
        };
        if kind == ProjectPresetKind::Filament
            && matches!(
                raw.get("filament_settings_id"),
                Some(RawConfigValue::List(items)) if items.is_empty()
            )
        {
            return Err(SliceError::EmbeddedFilamentPresetEmptyId);
        }
        let mut substitutions = Vec::new();
        super::settings::normalize_embedded(&mut raw, &mut substitutions);
        if raw.load_interrupted()
            || raw.normalize_loaded_composites().is_err()
            || raw.normalize_wire_vector_shapes().is_err()
            || raw.normalize_scalar_arrays().is_err()
        {
            continue;
        }
        let Some(name) = preset_name(&raw, kind)? else {
            continue;
        };
        let bytes = crate::project::export::write_preset_config(&raw, &name, &version)?;
        presets.push(ProjectPreset { kind, name, bytes });
    }
    Ok(presets)
}

fn embedded_version(raw: &ProjectSettingsRaw, generator: Option<&str>) -> Option<String> {
    let version = raw
        .entries()
        .find(|(key, _)| key.eq_ignore_ascii_case("version"))
        .and_then(|(_, value)| match value {
            RawConfigValue::Text(text) => crate::project::preset_version::parse(text),
            _ => None,
        });
    version
        .or_else(|| generator.and_then(crate::project::preset_version::parse))
        .or_else(|| Some("0.0.0.0".to_owned()))
}

fn preset_name(
    raw: &ProjectSettingsRaw,
    kind: ProjectPresetKind,
) -> Result<Option<String>, SliceError> {
    let id = match kind {
        ProjectPresetKind::Print => "print_settings_id",
        ProjectPresetKind::Filament => "filament_settings_id",
        ProjectPresetKind::Printer => "printer_settings_id",
    };
    let Some(value) = raw.get(id) else {
        return Ok(None);
    };
    Ok(match value {
        RawConfigValue::Text(text) => Some(text.clone()),
        RawConfigValue::List(items) => match items.first() {
            Some(RawConfigValue::Text(text)) => Some(text.clone()),
            None if kind == ProjectPresetKind::Filament => {
                return Err(SliceError::EmbeddedFilamentPresetEmptyId);
            }
            _ => None,
        },
        _ => None,
    })
}
