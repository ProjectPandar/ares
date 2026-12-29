//! Unsaved preset-change rows and the Transfer operation (`UnsavedChangesDialog.cpp:1756-1955`,
//! `Tab.cpp:2795-2870,7864-7938`).

use serde::Serialize;

use super::{
    PresetConfig, PresetRef,
    loaded::loaded_catalog,
    preset_editor::{draft, selected, spec},
};
use crate::{ConfigOverrides, SliceError, project::raw_settings::RawConfigValue};

/// Search keys that are dirty but never listed or transferred (`Tab.cpp:1915-1930`).
const HIDDEN: [&str; 3] = [
    "printer_model",
    "default_print_profile",
    "printer_settings_id",
];

pub const NO_TRANSFER_VARIANT_MESSAGE: &str = "Switching to a printer with different extruder types or numbers will discard or reset changes to extruder or multi-nozzle-related parameters.";

#[derive(Clone, Debug, Serialize)]
pub struct PresetChangeRow {
    pub key: String,
    pub old_value: String,
    pub new_value: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct PresetTransfer {
    pub rows: Vec<PresetChangeRow>,
    pub transferable: bool,
    pub nameable: bool,
    pub no_transfer_variant: bool,
    pub dropped_variant_options: Vec<String>,
    pub config: PresetConfig,
}

fn pure_key(key: &str) -> &str {
    key.split_once('#').map_or(key, |(base, _)| base)
}

fn index_of(key: &str) -> Option<usize> {
    key.split_once('#')
        .and_then(|(_, index)| index.parse().ok())
}

fn render(value: Option<&RawConfigValue>, index: Option<usize>) -> String {
    let Some(value) = value else {
        return "N/A".to_owned();
    };
    if let Some(index) = index {
        let Some(RawConfigValue::List(values)) = Some(value) else {
            return "N/A".to_owned();
        };
        return values
            .get(index)
            .and_then(RawConfigValue::token)
            .unwrap_or_else(|| "N/A".to_owned());
    }
    match value {
        RawConfigValue::List(values)
            if values
                .iter()
                .any(|value| matches!(value, RawConfigValue::Text(text) if text == "nil")) =>
        {
            "N/A".to_owned()
        }
        RawConfigValue::List(values) => values
            .iter()
            .map(|value| value.token().unwrap_or_else(|| "N/A".to_owned()))
            .collect::<Vec<_>>()
            .join(","),
        _ => value.token().unwrap_or_else(|| "N/A".to_owned()),
    }
}

fn edited_config(
    catalog_json: &str,
    source: PresetRef<'_>,
    overrides: &ConfigOverrides,
) -> Result<(PresetConfig, PresetConfig), SliceError> {
    let kind = spec(source.kind)?;
    let loaded = loaded_catalog(catalog_json)?;
    let original = super::preset_editor::config_for(&loaded, &kind, source.name)?;
    let (edited, _) = draft(&kind, &original, overrides, None)?;
    Ok((original, edited))
}

fn rows_of(
    original: &PresetConfig,
    edited: &PresetConfig,
) -> Result<Vec<PresetChangeRow>, SliceError> {
    let mut keys = original.dirty_options_deep(edited, true)?;
    keys.retain(|key| {
        let base = pure_key(key);
        !HIDDEN.contains(&base) && base != "extruders_count"
    });
    let mut rows: Vec<_> = keys
        .into_iter()
        .map(|key| {
            let base = pure_key(&key);
            let index = index_of(&key);
            PresetChangeRow {
                old_value: render(original.0.get(base), index),
                new_value: render(edited.0.get(base), index),
                key,
            }
        })
        .collect();
    let old = variant_count(original.0.get("nozzle_diameter"));
    let new = variant_count(edited.0.get("nozzle_diameter"));
    if matches!(
        original.0.get("nozzle_diameter"),
        Some(RawConfigValue::List(_))
    ) && old != new
    {
        rows.push(PresetChangeRow {
            key: "extruders_count".to_owned(),
            old_value: old.to_string(),
            new_value: new.to_string(),
        });
    }
    Ok(rows)
}

pub fn preset_change_rows(
    catalog_json: &str,
    source: PresetRef<'_>,
    overrides: &ConfigOverrides,
) -> Result<Vec<PresetChangeRow>, SliceError> {
    let (original, edited) = edited_config(catalog_json, source, overrides)?;
    rows_of(&original, &edited)
}

fn variant_count(value: Option<&RawConfigValue>) -> usize {
    match value {
        Some(RawConfigValue::List(values)) => values.len(),
        _ => 1,
    }
}

fn value_list(value: Option<&RawConfigValue>) -> Vec<String> {
    match value {
        Some(RawConfigValue::List(values)) => values
            .iter()
            .map(|value| value.token().unwrap_or_default())
            .collect(),
        _ => Vec::new(),
    }
}

fn set_value(
    config: &mut PresetConfig,
    key: &str,
    edited: &RawConfigValue,
) -> Result<(), SliceError> {
    let base = pure_key(key);
    match index_of(key) {
        Some(index) => {
            let Some(RawConfigValue::List(values)) = config.0.get_mut(base) else {
                return Ok(());
            };
            let Some(RawConfigValue::List(source)) = Some(edited) else {
                return Ok(());
            };
            if !source.is_empty() {
                let value = source[index.min(source.len() - 1)].clone();
                if index < values.len() {
                    values[index] = value;
                } else {
                    values.resize(index + 1, value.clone());
                    values[index] = value;
                }
            }
        }
        None => {
            config.0.insert(base.to_owned(), edited.clone());
        }
    }
    Ok(())
}

/// Transfer the ticked options onto the target preset config. `selected` `None` ticks every row.
pub fn preset_transfer(
    catalog_json: &str,
    source: PresetRef<'_>,
    overrides: &ConfigOverrides,
    target_name: &str,
    selected_keys: Option<&[String]>,
) -> Result<PresetTransfer, SliceError> {
    let kind = spec(source.kind)?;
    let loaded = loaded_catalog(catalog_json)?;
    let (original, edited) = edited_config(catalog_json, source, overrides)?;
    let rows = rows_of(&original, &edited)?;
    let target = selected(loaded.collection(kind.kind)?, &kind, target_name)?
        .config
        .clone();
    let source_type = value_list(edited.0.get("filament_type"))
        .first()
        .cloned()
        .unwrap_or_default();
    let target_type = value_list(target.0.get("filament_type"))
        .first()
        .cloned()
        .unwrap_or_default();
    let type_mismatch = kind.kind == crate::ProfileKind::Filament && source_type != target_type;
    let nameable = target_name != source.name;
    let own_printer = kind.kind == crate::ProfileKind::Machine && target_name == source.name;
    let transferable = !type_mismatch && !own_printer;
    let no_transfer_variant = kind.kind == crate::ProfileKind::Machine
        && variant_count(edited.0.get("printer_extruder_variant"))
            != variant_count(target.0.get("printer_extruder_variant"));
    let selected_keys = selected_keys.unwrap_or(&[]);
    let mut config = target.clone();
    let mut dropped_variant_options = Vec::new();
    let selected_row = |row: &PresetChangeRow| {
        selected_keys.is_empty() || selected_keys.iter().any(|key| key == &row.key)
    };
    if no_transfer_variant {
        for row in &rows {
            if selected_row(row) && row.key.contains('#') {
                dropped_variant_options.push(row.key.clone());
            }
        }
    }
    if transferable {
        for row in &rows {
            if !selected_row(row) || dropped_variant_options.contains(&row.key) {
                continue;
            }
            if row.key == "extruders_count" {
                continue;
            }
            let base = pure_key(&row.key);
            if let Some(value) = edited.0.get(base) {
                set_value(&mut config, &row.key, value)?;
            }
        }
    }
    Ok(PresetTransfer {
        rows,
        transferable,
        nameable,
        no_transfer_variant,
        dropped_variant_options,
        config,
    })
}

fn apply_selected(
    config: &mut PresetConfig,
    inputs: (&PresetConfig, &PresetConfig),
    rows: &[PresetChangeRow],
    selected_keys: &[String],
    transfer: bool,
) -> Result<(), SliceError> {
    let (original, edited) = inputs;
    let ticked = |key: &str| selected_keys.iter().any(|selected| selected == key);
    for row in rows {
        let base = pure_key(&row.key);
        if row.key == "extruders_count" {
            continue;
        }
        if transfer && !ticked(&row.key) {
            continue;
        }
        let Some(value) = edited.0.get(base) else {
            continue;
        };
        if transfer {
            set_value(config, &row.key, value)?;
        } else if !ticked(&row.key)
            && let Some(old) = original.0.get(base)
        {
            set_value(config, &row.key, old)?;
        }
    }
    Ok(())
}

/// The config a Save action writes after putting the unticked rows back to the old values.
pub fn preset_saved_config(
    catalog_json: &str,
    source: PresetRef<'_>,
    overrides: &ConfigOverrides,
    selected_keys: &[String],
) -> Result<PresetConfig, SliceError> {
    let (original, edited) = edited_config(catalog_json, source, overrides)?;
    let rows = rows_of(&original, &edited)?;
    let mut config = edited.clone();
    apply_selected(
        &mut config,
        (&original, &edited),
        &rows,
        selected_keys,
        false,
    )?;
    Ok(config)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum UnsavedLeave {
    NewProject,
    OpenProject,
    Close,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum UnsavedAction {
    Transfer,
    Discard,
    Save,
}

#[derive(Clone, Debug, Serialize)]
pub struct ProjectPresetPrompt {
    pub title: String,
    pub header: String,
    pub actions: Vec<UnsavedAction>,
    pub remember: bool,
    pub first_question: bool,
}

pub const PROJECT_UNSAVED_QUESTION: &str =
    "The current project has unsaved changes. Would you like to save before continuing?";

/// The second preset question of new/open/close (`GUI_App.cpp:9358-9490`).
pub fn project_preset_prompt(
    leave: UnsavedLeave,
    project_saved: bool,
) -> Option<ProjectPresetPrompt> {
    let (actions, remember, transfer) = match leave {
        UnsavedLeave::NewProject => {
            let mut actions = vec![UnsavedAction::Transfer, UnsavedAction::Discard];
            if !project_saved {
                actions.push(UnsavedAction::Save);
            }
            (actions, true, true)
        }
        UnsavedLeave::OpenProject | UnsavedLeave::Close => {
            if project_saved {
                return None;
            }
            (
                vec![UnsavedAction::Discard, UnsavedAction::Save],
                true,
                false,
            )
        }
    };
    Some(ProjectPresetPrompt {
        title: "Transfer or discard changes".to_owned(),
        header: unsaved_header("", transfer),
        actions,
        remember,
        first_question: false,
    })
}

/// `UnsavedChangesDialog::update()` title/header texts (`:1270-1310`).
pub fn unsaved_header(preset_name: &str, transfer: bool) -> String {
    let tail = if transfer {
        "You can save or discard the preset values you have modified, or choose to transfer the values you have modified to the new preset."
    } else {
        "You can save or discard the preset values you have modified."
    };
    if preset_name.is_empty() {
        tail.to_owned()
    } else {
        format!("You have changed some settings of preset \"{preset_name}\".\n{tail}")
    }
}

pub const SAVE_PRESET_CHOICE_KEY: &str = "save_preset_choise";
pub const SAVE_PROJECT_CHOICE_KEY: &str = "save_project_choise";

/// `UnsavedChangesDialog::ShowModal` (`:916-930`): action number 1/2/3, used only
/// when the matching button is offered. A remembered Save still opens the dialog.
pub fn remembered_preset_action(
    value: Option<i64>,
    actions: &[UnsavedAction],
) -> Option<UnsavedAction> {
    let action = match value? {
        1 => UnsavedAction::Transfer,
        2 => UnsavedAction::Discard,
        3 => UnsavedAction::Save,
        _ => return None,
    };
    let allowed = match action {
        UnsavedAction::Transfer => actions.contains(&UnsavedAction::Transfer),
        UnsavedAction::Discard => actions.contains(&UnsavedAction::Save),
        UnsavedAction::Save => true,
    };
    (allowed && !(action == UnsavedAction::Save)).then_some(action)
}

/// `Tab::may_discard_current_dirty_preset`: Transfer availability.
pub fn transfer_missing(
    kind: crate::ProfileKind,
    target_exists: bool,
    filament_type_matches: bool,
    own_printer: bool,
) -> Option<&'static str> {
    if !target_exists {
        return Some("no_target");
    }
    if kind == crate::ProfileKind::Machine && own_printer {
        return Some("no_transfer");
    }
    if kind == crate::ProfileKind::Filament && !filament_type_matches {
        return Some("type_changed");
    }
    None
}

/// Save opens another name dialog only for system, default or bundle presets;
/// user and project presets overwrite their own name directly (`Tab.cpp:8270-8310`).
pub fn save_needs_name_dialog(info: &super::PresetInfo) -> bool {
    info.system || info.default || info.from_bundle
}
