//! Project-embedded preset members (`bbs_3mf.cpp:2069-2082,2824-2918`).
use std::collections::BTreeSet;

use serde_json::Value;

use super::{PackagePath, ProjectArchive};
use crate::SliceError;
use crate::project::domain::{ProjectPreset, ProjectPresetKind};

pub(super) fn load(
    archive: &mut ProjectArchive<'_>,
    paths: &BTreeSet<PackagePath>,
) -> Result<Vec<ProjectPreset>, SliceError> {
    let mut presets = Vec::new();
    for path in paths {
        let name = path.as_str();
        let lower = name.to_ascii_lowercase();
        let kind = if lower.starts_with("metadata/process_settings_") {
            ProjectPresetKind::Print
        } else if lower.starts_with("metadata/filament_settings_") {
            ProjectPresetKind::Filament
        } else if lower.starts_with("metadata/machine_settings_") {
            ProjectPresetKind::Printer
        } else if lower.starts_with("metadata/print_setting_") {
            ProjectPresetKind::Print
        } else {
            continue;
        };
        let bytes = archive.read(path)?;
        let Ok(value) = serde_json::from_slice::<Value>(&bytes) else {
            continue;
        };
        let preset_name = match kind {
            ProjectPresetKind::Print => value.get("print_settings_id"),
            ProjectPresetKind::Filament => value.get("filament_settings_id"),
            ProjectPresetKind::Printer => value.get("printer_settings_id"),
        }
        .and_then(|value| match value {
            Value::String(text) => Some(text.clone()),
            Value::Array(items) => items.first().and_then(Value::as_str).map(str::to_owned),
            _ => None,
        });
        let Some(preset_name) = preset_name.filter(|name| !name.is_empty()) else {
            continue;
        };
        presets.push(ProjectPreset {
            kind,
            name: preset_name,
            bytes,
        });
    }
    Ok(presets)
}
