use super::PlaterSession;
use crate::SliceError;
use crate::profiles::PresetCatalogHandle;
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

impl PlaterSession {
    /// The selected printer, process and filament names as a selection JSON.
    pub fn selected_preset_names_json(&self) -> Result<String, SliceError> {
        let (machine, process, filaments) = if let Some(opened) = &self.opened_selection {
            opened.selected_names()
        } else {
            let raw = &self.project.documents().project_settings_raw;
            let first = |key| raw_strings(raw, key).into_iter().next().unwrap_or_default();
            (
                first("printer_settings_id"),
                first("print_settings_id"),
                raw_strings(raw, "filament_settings_id"),
            )
        };
        if machine.is_empty() || process.is_empty() || filaments.is_empty() {
            return Err(SliceError::InvalidInput(
                "project selection names are missing".to_owned(),
            ));
        }
        serde_json::to_string(
            &serde_json::json!({"machine": machine, "process": process, "filaments": filaments}),
        )
        .map_err(|error| {
            SliceError::InvalidInput(format!("selection names cannot serialize: {error}"))
        })
    }

    /// The selection's reduced catalog JSON for a helper engine.
    pub fn selection_catalog_json(
        &self,
        catalog: &PresetCatalogHandle,
        selection_json: &str,
    ) -> Result<String, SliceError> {
        let value: serde_json::Value = serde_json::from_str(selection_json).map_err(|error| {
            SliceError::InvalidInput(format!("invalid selection JSON: {error}"))
        })?;
        let names = if value
            .get("from_project")
            .and_then(serde_json::Value::as_bool)
            == Some(true)
        {
            self.selected_preset_names_json()?
        } else {
            selection_json.to_owned()
        };
        catalog.selection_catalog_json(&names)
    }
}

fn raw_strings(raw: &ProjectSettingsRaw, key: &str) -> Vec<String> {
    match raw.get(key) {
        Some(RawConfigValue::List(values)) => values
            .iter()
            .map(|value| match value {
                RawConfigValue::Text(text) => text.clone(),
                other => other.token().unwrap_or_default(),
            })
            .collect(),
        Some(RawConfigValue::Text(text)) => vec![text.clone()],
        _ => Vec::new(),
    }
}
