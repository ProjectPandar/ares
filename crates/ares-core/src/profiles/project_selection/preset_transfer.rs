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

pub struct TransferTarget<'a> {
    pub name: &'a str,
    pub selected: Option<&'a [String]>,
    pub old_printer: Option<&'a str>,
    pub new_printer: Option<&'a str>,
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

fn render(key: &str, value: Option<&RawConfigValue>, index: Option<usize>) -> String {
    let indexed = index.map(|index| format!("{key}#{index}"));
    super::preset_value_text::get_string_value(indexed.as_deref().unwrap_or(key), value)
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
                old_value: render(base, original.0.get(base), index),
                new_value: render(base, edited.0.get(base), index),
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
    destination: TransferTarget<'_>,
) -> Result<PresetTransfer, SliceError> {
    let kind = spec(source.kind)?;
    let loaded = loaded_catalog(catalog_json)?;
    let (original, edited) = edited_config(catalog_json, source, overrides)?;
    let rows = rows_of(&original, &edited)?;
    let target = selected(loaded.collection(kind.kind)?, &kind, destination.name)?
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
    let nameable = destination.name != source.name;
    // Tab.cpp:7603-7604: the printer tab never transfers its own dirty preset.
    let transferable = !type_mismatch && kind.kind != crate::ProfileKind::Machine;
    let printer_variants = |name: Option<&str>| -> Option<Vec<String>> {
        let printer = name?;
        let printer_spec = spec("machine").ok()?;
        let collection = loaded.collection(crate::ProfileKind::Machine).ok()?;
        let record = selected(collection, &printer_spec, printer).ok()?;
        Some(value_list(record.config.0.get("printer_extruder_variant")))
    };
    let old_variants = printer_variants(destination.old_printer);
    let new_variants = printer_variants(destination.new_printer);
    // Tab.cpp:7663-7674: the dirty process/filament compares the old and new printer variant lists.
    let no_transfer_variant = matches!(
        kind.kind,
        crate::ProfileKind::Process | crate::ProfileKind::Filament
    ) && old_variants.is_some()
        && new_variants.is_some()
        && old_variants != new_variants;
    let mut config = target.clone();
    let mut dropped_variant_options = Vec::new();
    // None ticks every row; Some([]) ticks nothing.
    let selected_row = |row: &PresetChangeRow| {
        destination
            .selected
            .map_or(true, |keys| keys.iter().any(|key| key == &row.key))
    };
    if no_transfer_variant {
        for row in &rows {
            if selected_row(row)
                && row.key.contains('#')
                && !PresetConfig::whole_list(pure_key(&row.key))
            {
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

fn apply_unselected(
    config: &mut PresetConfig,
    original: &PresetConfig,
    edited: &PresetConfig,
    rows: &[PresetChangeRow],
    selected_keys: &[String],
) -> Result<(), SliceError> {
    let ticked = |key: &str| selected_keys.iter().any(|selected| selected == key);
    for row in rows {
        let base = pure_key(&row.key);
        if row.key == "extruders_count" {
            continue;
        }
        if !ticked(&row.key)
            && edited.0.get(base).is_some()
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
    apply_unselected(&mut config, &original, &edited, &rows, selected_keys)?;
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
    let (title, tail) = match leave {
        UnsavedLeave::NewProject => (
            "Creating a new project",
            if transfer {
                "You can discard the preset values you have modified, or choose to transfer the modified values to the new project"
            } else {
                "You can save or discard the preset values you have modified."
            },
        ),
        UnsavedLeave::OpenProject => (
            "Load project",
            "You can save or discard the preset values you have modified.",
        ),
        UnsavedLeave::Close => (
            "Closing application",
            "You can save or discard the preset values you have modified.",
        ),
    };
    Some(ProjectPresetPrompt {
        title: title.to_owned(),
        header: format!("You have previously modified your settings.\n{tail}"),
        actions,
        remember,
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
        return format!("You have previously modified your settings.\n{tail}");
    }
    format!("You have changed some settings of preset \"{preset_name}\".\n{tail}")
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

/// Keep selected changes for a new project (`GUI_App.cpp:9451-9484`): only unindexed whole
/// vectors transfer and `extruders_count` changes the number of extruders.
pub fn preset_keep_config(
    catalog_json: &str,
    source: PresetRef<'_>,
    overrides: &ConfigOverrides,
    selected_keys: Option<&[String]>,
) -> Result<PresetConfig, SliceError> {
    let (original, edited) = edited_config(catalog_json, source, overrides)?;
    let rows = rows_of(&original, &edited)?;
    let mut config = PresetConfig::defaults(spec(source.kind)?.kind)?;
    for row in rows {
        let selected = selected_keys.map_or(true, |keys| keys.iter().any(|key| key == &row.key));
        if !selected || row.key.contains('#') {
            continue;
        }
        if row.key == "extruders_count" {
            let count: usize = row.new_value.parse().unwrap_or(1);
            if let Some(RawConfigValue::List(diameters)) = edited.0.get("nozzle_diameter") {
                let value = diameters
                    .last()
                    .cloned()
                    .unwrap_or(RawConfigValue::Text("0.4".to_owned()));
                config.0.insert(
                    "nozzle_diameter".to_owned(),
                    RawConfigValue::List(vec![value; count.max(1)]),
                );
            }
            continue;
        }
        if let Some(value) = edited.0.get(&row.key) {
            config.0.insert(row.key, value.clone());
        }
    }
    Ok(config)
}
