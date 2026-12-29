use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::super::PresetRef;
use super::super::loaded::loaded_catalog;
use super::super::preset_editor::invalid;
use super::super::preset_save::{PresetSaveOptions, preset_save_as_with_options};
use crate::{ConfigOverrides, ProfileKind, SliceError};

#[derive(Clone, Debug, Deserialize)]
pub struct FilamentCloneSource {
    pub preset: String,
    pub compatible_printer: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CloneFilamentPresetsRequest {
    pub sources: Vec<FilamentCloneSource>,
    pub name: String,
    pub filament_id: String,
    pub vendor: String,
    pub filament_type: String,
    #[serde(default)]
    pub force_rewritten: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct GeneratedPreset {
    pub kind: &'static str,
    pub name: String,
    pub document: Value,
}

#[derive(Clone, Debug, Serialize)]
pub struct ClonePresetsResult {
    pub presets: Vec<GeneratedPreset>,
    pub failures: Vec<String>,
}

pub fn clone_presets_for_filament(
    catalog_json: &str,
    request: &CloneFilamentPresetsRequest,
) -> Result<ClonePresetsResult, SliceError> {
    let loaded = loaded_catalog(catalog_json)?;
    let collection = loaded.collection(ProfileKind::Filament)?;
    let mut targets = Vec::new();
    let mut failures = Vec::new();
    for source in &request.sources {
        let name = format!("{} @{}", request.name, source.compatible_printer);
        if collection.find(&name).is_some() {
            failures.push(name.clone());
        }
        targets.push((source, name));
    }
    if !failures.is_empty() && !request.force_rewritten {
        return Ok(ClonePresetsResult {
            presets: Vec::new(),
            failures,
        });
    }
    let mut presets = Vec::new();
    for (source, name) in targets {
        let overrides = ConfigOverrides::from_json(
            &serde_json::to_vec(&json!({
                "filament_vendor": [request.vendor],
                "compatible_printers": [source.compatible_printer],
                "filament_type": [request.filament_type],
            }))
            .map_err(|error| invalid(error.to_string()))?,
        )?;
        let bytes = preset_save_as_with_options(
            catalog_json,
            PresetRef {
                kind: "filament",
                name: &source.preset,
            },
            &name,
            &overrides,
            &PresetSaveOptions {
                overwrite: request.force_rewritten,
                detach: true,
                ..PresetSaveOptions::default()
            },
        )?;
        let mut document: Value = serde_json::from_slice(&bytes).map_err(|error| {
            invalid(format!(
                "generated filament preset is invalid JSON: {error}"
            ))
        })?;
        if let Value::Object(map) = &mut document {
            map.insert(
                "filament_id".to_owned(),
                Value::String(request.filament_id.clone()),
            );
        }
        presets.push(GeneratedPreset {
            kind: "filament",
            name,
            document,
        });
    }
    Ok(ClonePresetsResult { presets, failures })
}
