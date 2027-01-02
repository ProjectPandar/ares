//! The presets selected when a project opens (`PresetBundle::load_config_model`).

use std::collections::BTreeMap;

use serde::Serialize;

use super::selection::OpenedSelection;
use crate::project::raw_settings::RawConfigValue;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenedOrigin {
    System,
    ProjectEmbedded,
    External,
    User,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(untagged)]
pub enum OpenedValue {
    Text(String),
    List(Vec<OpenedValue>),
    Null,
}

impl From<&RawConfigValue> for OpenedValue {
    fn from(value: &RawConfigValue) -> Self {
        match value {
            RawConfigValue::Text(text) => Self::Text(text.clone()),
            RawConfigValue::Number(number) => Self::Text(number.to_string()),
            RawConfigValue::Flag(flag) => Self::Text(if *flag { "1" } else { "0" }.to_owned()),
            RawConfigValue::List(values) => Self::List(
                values
                    .iter()
                    .map(|value| match value {
                        RawConfigValue::Null => Self::Null,
                        RawConfigValue::Text(text) => Self::Text(text.clone()),
                        other => Self::Text(other.token().unwrap_or_default()),
                    })
                    .collect(),
            ),
            RawConfigValue::Object(values) => Self::List(
                values
                    .iter()
                    .map(|(key, value)| {
                        Self::Text(format!("{key}={}", value.token().unwrap_or_default()))
                    })
                    .collect(),
            ),
            RawConfigValue::Null => Self::Null,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OpenedPreset {
    pub name: String,
    pub dirty: bool,
    pub dirty_options: Vec<String>,
    pub values: BTreeMap<String, OpenedValue>,
    pub origin: OpenedOrigin,
    pub inherits: Option<String>,
    pub colour: Option<String>,
    pub compatible: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OpenedPresetDocument {
    pub kind: crate::ProfileKind,
    pub name: String,
    pub origin: OpenedOrigin,
    pub document: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct OpenedPresets {
    pub printer: OpenedPreset,
    pub process: OpenedPreset,
    pub filaments: Vec<OpenedPreset>,
    pub project_presets: Vec<ProjectEmbeddedPreset>,
    pub documents: Vec<OpenedPresetDocument>,
    pub slots: crate::FilamentSlotState,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ProjectEmbeddedPreset {
    pub name: String,
    pub kind: crate::ProfileKind,
    pub parent: Option<String>,
}

fn origin(record: &super::super::project_selection::PresetRecord) -> OpenedOrigin {
    if record.system {
        OpenedOrigin::System
    } else if record.external {
        OpenedOrigin::External
    } else if record.project_local {
        OpenedOrigin::ProjectEmbedded
    } else {
        OpenedOrigin::User
    }
}

fn preset(
    state: &super::super::project_selection::PresetCollectionState,
    colour: Option<String>,
) -> OpenedPreset {
    let dirty_options: Vec<String> = state
        .dirty_options
        .iter()
        .filter(|key| {
            !matches!(
                key.as_str(),
                "print_settings_id" | "filament_settings_id" | "printer_settings_id" | "inherits"
            )
        })
        .cloned()
        .collect();
    let mut values: BTreeMap<String, OpenedValue> = dirty_options
        .iter()
        .filter_map(|key| {
            state
                .edited
                .config
                .0
                .get(key)
                .map(|value| (key.clone(), OpenedValue::from(value)))
        })
        .collect();
    let edited_inherits = state
        .edited
        .config
        .0
        .get("inherits")
        .and_then(|value| value.token())
        .unwrap_or_default();
    let selected_inherits = state
        .selected
        .config
        .0
        .get("inherits")
        .and_then(|value| value.token())
        .unwrap_or_default();
    if edited_inherits != selected_inherits {
        values.insert("inherits".to_owned(), OpenedValue::Text(edited_inherits));
    }
    OpenedPreset {
        name: state.edited.name.clone(),
        dirty: state.dirty,
        dirty_options,
        values,
        origin: origin(&state.selected),
        inherits: state
            .selected
            .config
            .0
            .get("inherits")
            .and_then(|value| value.token())
            .filter(|value| !value.is_empty()),
        colour,
        compatible: true,
    }
}

impl OpenedSelection {
    pub(crate) fn presets(&self) -> OpenedPresets {
        let colours: Vec<String> = match self.raw.get("filament_colour") {
            Some(RawConfigValue::List(values)) => {
                values.iter().filter_map(|value| value.token()).collect()
            }
            _ => Vec::new(),
        };
        // The page sends process values as plain overrides; `inherits` travels only in the group.
        let mut process = preset(&self.selection.process, None);
        process.values.remove("inherits");
        let filaments = self
            .selection
            .filaments
            .iter()
            .enumerate()
            .map(|(slot, state)| {
                let mut preset = preset(state, colours.get(slot).cloned());
                let printer_inherits = self.selection.printer.selected.config.string("inherits");
                let inherited = (!printer_inherits.is_empty()).then_some(printer_inherits.as_str());
                let excluded = self.excluded_from.get(slot).is_some_and(|set| {
                    set.contains(&self.selection.printer.selected.name)
                        || inherited.is_some_and(|parent| set.contains(parent))
                });
                preset.compatible = !excluded
                    && crate::profiles::compatible::config_compatible_with_printer(
                        &state.edited.config,
                        &self.selection.printer.selected.name,
                        &self.selection.printer.edited.config,
                        self.selection.printer.selected.system,
                        inherited,
                    );
                preset
            })
            .collect();
        OpenedPresets {
            printer: preset(&self.selection.printer, None),
            process,
            filaments,
            project_presets: self.project_presets.clone(),
            documents: self.documents.clone(),
            slots: crate::profiles::ams_sync::slot_state(&self.raw),
        }
    }

    pub(super) fn refresh_documents(&mut self) -> Result<(), crate::SliceError> {
        let mut documents = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        append_project_documents(
            &mut documents,
            &mut seen,
            crate::ProfileKind::Machine,
            &self.selection.printer,
            &self.project_preset_bytes,
        )?;
        append_project_documents(
            &mut documents,
            &mut seen,
            crate::ProfileKind::Process,
            &self.selection.process,
            &self.project_preset_bytes,
        )?;
        for state in &self.selection.filaments {
            append_project_documents(
                &mut documents,
                &mut seen,
                crate::ProfileKind::Filament,
                state,
                &self.project_preset_bytes,
            )?;
        }
        self.documents = documents;
        Ok(())
    }
}

fn append_project_documents(
    documents: &mut Vec<OpenedPresetDocument>,
    seen: &mut std::collections::BTreeSet<(crate::ProfileKind, String)>,
    kind: crate::ProfileKind,
    state: &super::super::project_selection::PresetCollectionState,
    project_bytes: &std::collections::BTreeMap<(crate::ProfileKind, String), Vec<u8>>,
) -> Result<(), crate::SliceError> {
    for record in state.records.iter().chain(std::iter::once(&state.selected)) {
        if !record.project_local || !seen.insert((kind, record.name.clone())) {
            continue;
        }
        let preset_origin = origin(record);
        let bytes = match project_bytes
            .get(&(kind, record.name.clone()))
            .filter(|_| !record.config.string("inherits").is_empty())
        {
            Some(bytes) => bytes.clone(),
            None => {
                let raw = record.config.0.clone();
                crate::project::export::write_preset_config(
                    &raw,
                    &record.name,
                    &record.version,
                    match preset_origin {
                        OpenedOrigin::External => "User",
                        OpenedOrigin::ProjectEmbedded => "project",
                        OpenedOrigin::System | OpenedOrigin::User => "project",
                    },
                )?
            }
        };
        let mut document = String::from_utf8(bytes).map_err(|_| {
            crate::SliceError::InvalidInput("preset document is not valid UTF-8".to_owned())
        })?;
        if matches!(preset_origin, OpenedOrigin::External) {
            let mut value: serde_json::Value = serde_json::from_str(&document)
                .map_err(|error| crate::SliceError::InvalidInput(error.to_string()))?;
            value["complete"] = serde_json::Value::Bool(true);
            document = serde_json::to_string(&value)
                .map_err(|error| crate::SliceError::InvalidInput(error.to_string()))?;
        }
        documents.push(OpenedPresetDocument {
            kind,
            name: record.name.clone(),
            origin: preset_origin,
            document,
        });
    }
    Ok(())
}
