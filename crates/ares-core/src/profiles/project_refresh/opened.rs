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
    Number(f64),
    Flag(bool),
    List(Vec<OpenedValue>),
    Null,
}

impl From<&RawConfigValue> for OpenedValue {
    fn from(value: &RawConfigValue) -> Self {
        match value {
            RawConfigValue::Text(text) => Self::Text(text.clone()),
            RawConfigValue::Number(number) => number
                .as_f64()
                .map_or(Self::Text(number.to_string()), Self::Number),
            RawConfigValue::Flag(flag) => Self::Flag(*flag),
            RawConfigValue::List(values) => Self::List(values.iter().map(Self::from).collect()),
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
pub struct OpenedPresets {
    pub printer: OpenedPreset,
    pub process: OpenedPreset,
    pub filaments: Vec<OpenedPreset>,
    pub project_presets: Vec<ProjectEmbeddedPreset>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ProjectEmbeddedPreset {
    pub name: String,
    pub kind: String,
    pub parent: Option<String>,
}

pub type OpenedPresetProject = ProjectEmbeddedPreset;

fn origin(record: &super::super::project_selection::PresetRecord) -> OpenedOrigin {
    if record.system {
        OpenedOrigin::System
    } else if record.project_local {
        OpenedOrigin::ProjectEmbedded
    } else if record.external {
        OpenedOrigin::External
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
    let values = dirty_options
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
        let filaments = self
            .selection
            .filaments
            .iter()
            .enumerate()
            .map(|(slot, state)| {
                let mut preset = preset(state, colours.get(slot).cloned());
                let printer_name = &self.selection.printer.selected.name;
                let printers = state.edited.config.0.get("compatible_printers");
                preset.compatible = match printers {
                    Some(crate::project::raw_settings::RawConfigValue::List(items))
                        if !items.is_empty() =>
                    {
                        items
                            .iter()
                            .filter_map(|value| value.token())
                            .any(|name| name == *printer_name)
                    }
                    Some(crate::project::raw_settings::RawConfigValue::Text(text))
                        if !text.is_empty() =>
                    {
                        text.as_str() == printer_name.as_str()
                    }
                    _ => true,
                };
                preset
            })
            .collect();
        OpenedPresets {
            printer: preset(&self.selection.printer, None),
            process: preset(&self.selection.process, None),
            filaments,
            project_presets: self.project_presets.clone(),
        }
    }
}
