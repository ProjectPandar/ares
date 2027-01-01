use super::super::PresetRef;
use super::super::loaded::loaded_catalog;
use super::super::preset_editor::invalid;
use super::super::preset_save::{PresetSaveOptions, preset_save_as_with_options};
use crate::{ConfigOverrides, ProfileKind, SliceError};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
#[derive(Clone, Debug, Deserialize)]
pub struct FilamentCloneRow {
    pub preset: String,
    pub compatible_printer: String,
    #[serde(default = "ask")]
    pub decision: String,
}
fn ask() -> String {
    "ask".to_owned()
}
#[derive(Clone, Debug, Deserialize)]
pub struct CloneFilamentPresetsRequest {
    pub rows: Vec<FilamentCloneRow>,
    pub name: String,
    pub filament_id: String,
    pub vendor: String,
    pub filament_type: String,
}
#[derive(Clone, Debug, Serialize)]
pub struct FilamentCloneRowResult {
    pub preset: String,
    pub compatible_printer: String,
    pub name: String,
    pub document: Option<Value>,
    pub taken: Option<String>,
    pub skipped: bool,
}
#[derive(Clone, Debug, Serialize)]
pub struct CloneFilamentPresetsResult {
    pub rows: Vec<FilamentCloneRowResult>,
}
pub fn clone_presets_for_filament(
    catalog_json: &str,
    request: &CloneFilamentPresetsRequest,
) -> Result<CloneFilamentPresetsResult, SliceError> {
    let loaded = loaded_catalog(catalog_json)?;
    let coll = loaded.collection(ProfileKind::Filament)?;
    let mut created = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for row in &request.rows {
        let name = format!("{} @{}", request.name, row.compatible_printer);
        if row.decision == "skip" {
            out.push(FilamentCloneRowResult {
                preset: row.preset.clone(),
                compatible_printer: row.compatible_printer.clone(),
                name,
                document: None,
                taken: None,
                skipped: true,
            });
            continue;
        }
        if (coll.find(&name).is_some() || created.contains(&name)) && row.decision != "force" {
            out.push(FilamentCloneRowResult {
                preset: row.preset.clone(),
                compatible_printer: row.compatible_printer.clone(),
                name: name.clone(),
                document: None,
                taken: Some(name),
                skipped: false,
            });
            continue;
        }
        let overrides=ConfigOverrides::from_json(&serde_json::to_vec(&json!({"filament_vendor":[request.vendor],"compatible_printers":[row.compatible_printer],"filament_type":[request.filament_type]})).map_err(|e| invalid(e.to_string()))?)?;
        let bytes = preset_save_as_with_options(
            catalog_json,
            PresetRef {
                kind: "filament",
                name: &row.preset,
            },
            &name,
            &overrides,
            &PresetSaveOptions {
                overwrite: row.decision == "force",
                detach: true,
                ..PresetSaveOptions::default()
            },
        )?;
        let mut doc: Value = serde_json::from_slice(&bytes)
            .map_err(|e| invalid(format!("generated filament preset is invalid JSON: {e}")))?;
        if let Value::Object(m) = &mut doc {
            m.insert(
                "filament_id".into(),
                Value::String(request.filament_id.clone()),
            );
        }
        created.insert(name.clone());
        out.push(FilamentCloneRowResult {
            preset: row.preset.clone(),
            compatible_printer: row.compatible_printer.clone(),
            name,
            document: Some(doc),
            taken: None,
            skipped: false,
        });
    }
    Ok(CloneFilamentPresetsResult { rows: out })
}
