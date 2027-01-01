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
pub(super) const HIDDEN: [&str; 3] = [
    "printer_model",
    "default_print_profile",
    "printer_settings_id",
];

pub const NO_TRANSFER_VARIANT_MESSAGE: &str = "Switching to a printer with different extruder types or numbers will discard or reset changes to extruder or multi-nozzle-related parameters.";

#[derive(Clone, Debug, Serialize)]
pub struct RowVariant {
    pub name: String,
    pub extruder_id: Option<i32>,
    pub several_on_extruder: bool,
    pub ambiguous: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct PresetChangeRow {
    pub key: String,
    pub(crate) old: Option<RawConfigValue>,
    pub(crate) new: Option<RawConfigValue>,
    pub variant: Option<RowVariant>,
}

/// Whether the edited preset is switched itself or follows a process/printer switch.
pub enum TransferSwitch<'a> {
    OwnPreset,
    FollowsProcess,
    FollowsPrinter {
        old_printer: &'a str,
        new_printer: &'a str,
    },
}

pub struct TransferTarget<'a> {
    pub name: &'a str,
    pub selected: Option<&'a [String]>,
    pub switch: TransferSwitch<'a>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PresetTransfer {
    pub rows: Vec<PresetChangeRow>,
    pub transferable: bool,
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

pub(super) fn edited_config(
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

fn int_list(value: Option<&RawConfigValue>) -> Vec<i32> {
    match value {
        Some(RawConfigValue::List(values)) => values
            .iter()
            .map(|value| {
                value
                    .token()
                    .and_then(|token| token.parse().ok())
                    .unwrap_or(0)
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn variant_keys(kind: crate::ProfileKind) -> (&'static str, &'static str) {
    match kind {
        crate::ProfileKind::Process => ("print_extruder_variant", "print_extruder_id"),
        crate::ProfileKind::Filament => ("filament_extruder_variant", "filament_extruder_id"),
        crate::ProfileKind::Machine => ("printer_extruder_variant", "printer_extruder_id"),
    }
}

pub(super) fn has_variant_option(kind: crate::ProfileKind, base: &str) -> bool {
    match kind {
        crate::ProfileKind::Process => crate::print_options_with_variant().contains(&base),
        crate::ProfileKind::Filament => crate::filament_options_with_variant().contains(&base),
        crate::ProfileKind::Machine => {
            crate::printer_options_with_variant_1().contains(&base)
                || crate::printer_options_with_variant_2().contains(&base)
        }
    }
}

fn variant_position(kind: crate::ProfileKind, base: &str, index: usize) -> usize {
    if kind == crate::ProfileKind::Machine
        && crate::printer_options_with_variant_2().contains(&base)
    {
        index / 2
    } else {
        index
    }
}

fn rows_of(
    kind: crate::ProfileKind,
    original: &PresetConfig,
    edited: &PresetConfig,
) -> Result<Vec<PresetChangeRow>, SliceError> {
    let mut keys = original.dirty_options_deep(edited, true)?;
    let dirty_keys = keys.clone();
    keys.retain(|key| {
        let base = pure_key(key);
        !HIDDEN.contains(&base) && base != "extruders_count"
    });
    let (variant_key, id_key) = variant_keys(kind);
    let variants = value_list(edited.0.get(variant_key));
    let ids = int_list(edited.0.get(id_key));
    let mut dirty_per_option: std::collections::BTreeMap<&str, usize> =
        std::collections::BTreeMap::new();
    let mut dirty_per_extruder: std::collections::BTreeMap<(&str, i32), usize> =
        std::collections::BTreeMap::new();
    for dirty in &dirty_keys {
        let base = pure_key(dirty);
        *dirty_per_option.entry(base).or_default() += 1;
        let Some(index) = index_of(dirty) else {
            continue;
        };
        let position = variant_position(kind, base, index);
        if let Some(id) = ids.get(position) {
            *dirty_per_extruder.entry((base, *id)).or_default() += 1;
        }
    }
    let mut rows: Vec<_> = keys
        .into_iter()
        .map(|key| {
            let base = pure_key(&key);
            let variant = index_of(&key).and_then(|index| {
                if !has_variant_option(kind, base) {
                    return None;
                }
                let position = variant_position(kind, base, index);
                let name = variants.get(position)?.clone();
                let extruder_id = ids.get(position).copied();
                let ambiguous = dirty_per_option.get(base).copied().unwrap_or(0) > 1;
                let several_on_extruder = extruder_id.is_some_and(|id| {
                    dirty_per_extruder.get(&(base, id)).copied().unwrap_or(0) > 1
                });
                Some(RowVariant {
                    name,
                    extruder_id,
                    several_on_extruder,
                    ambiguous,
                })
            });
            PresetChangeRow {
                old: original.0.get(base).cloned(),
                new: edited.0.get(base).cloned(),
                key,
                variant,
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
            old: Some(RawConfigValue::Text(old.to_string())),
            new: Some(RawConfigValue::Text(new.to_string())),
            variant: None,
        });
    }
    Ok(rows)
}

pub fn preset_change_rows(
    catalog_json: &str,
    source: PresetRef<'_>,
    overrides: &ConfigOverrides,
) -> Result<Vec<PresetChangeRow>, SliceError> {
    let kind = spec(source.kind)?;
    let (original, edited) = edited_config(catalog_json, source, overrides)?;
    rows_of(kind.kind, &original, &edited)
}

pub(super) fn variant_count(value: Option<&RawConfigValue>) -> usize {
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
            let RawConfigValue::List(source) = edited else {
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
    let rows = rows_of(kind.kind, &original, &edited)?;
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
    let own_switch = matches!(destination.switch, TransferSwitch::OwnPreset);
    let type_mismatch =
        own_switch && kind.kind == crate::ProfileKind::Filament && source_type != target_type;
    // Tab.cpp:7603-7604: the printer tab never transfers its own dirty preset.
    let transferable = !type_mismatch && kind.kind != crate::ProfileKind::Machine;
    let (old_variants, new_variants) = match destination.switch {
        TransferSwitch::FollowsPrinter {
            old_printer,
            new_printer,
        } => {
            let printer_variants = |printer: &str| -> Result<Vec<String>, SliceError> {
                let printer_spec = spec("machine")?;
                let collection = loaded.collection(crate::ProfileKind::Machine)?;
                let record = selected(collection, &printer_spec, printer)?;
                Ok(value_list(record.config.0.get("printer_extruder_variant")))
            };
            (
                printer_variants(old_printer)?,
                printer_variants(new_printer)?,
            )
        }
        TransferSwitch::OwnPreset | TransferSwitch::FollowsProcess => (Vec::new(), Vec::new()),
    };
    // Tab.cpp:7663-7674: a dirty process/filament compares the old and new printer variant lists.
    let no_transfer_variant = matches!(destination.switch, TransferSwitch::FollowsPrinter { .. })
        && matches!(
            kind.kind,
            crate::ProfileKind::Process | crate::ProfileKind::Filament
        )
        && old_variants != new_variants;
    let mut config = target.clone();
    let mut dropped_variant_options = Vec::new();
    // None ticks every row; Some([]) ticks nothing.
    let selected_row = |row: &PresetChangeRow| {
        destination
            .selected
            .is_none_or(|keys| keys.iter().any(|key| key == &row.key))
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
    let kind = spec(source.kind)?;
    let (original, edited) = edited_config(catalog_json, source, overrides)?;
    let rows = rows_of(kind.kind, &original, &edited)?;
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

/// `UnsavedChangesDialog::ShowModal` (`:916-930`): action number 1/2/3. The bit test
/// `(1 << result) & (m_buttons | DONT_SAVE)` requires Transfer to have `KEEP`, Discard to
/// have `SAVE`, and accepts Save because `DONT_SAVE` is always OR'ed in.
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
    allowed.then_some(action)
}

/// Save opens another name dialog only for system, default or bundle presets;
/// user and project presets overwrite their own name directly (`Tab.cpp:8270-8310`).
pub fn save_needs_name_dialog(info: &super::PresetInfo) -> bool {
    info.system || info.default || info.from_bundle
}

/// Keep selected changes for a new project (`GUI_App.cpp:9440-9483`): all rows ticked leaves
/// the edited config; otherwise start from the saved preset, cut `#index` off kept keys and
/// apply the whole value, resizing printer extruders when `extruders_count` is kept.
pub fn preset_keep_config(
    catalog_json: &str,
    source: PresetRef<'_>,
    overrides: &ConfigOverrides,
    selected_keys: Option<&[String]>,
) -> Result<PresetConfig, SliceError> {
    let kind = spec(source.kind)?;
    let (original, edited) = edited_config(catalog_json, source, overrides)?;
    let rows = rows_of(kind.kind, &original, &edited)?;
    let ticked = |row: &PresetChangeRow| {
        selected_keys.is_none_or(|keys| keys.iter().any(|key| key == &row.key))
    };
    if rows.iter().all(ticked) {
        return Ok(edited);
    }
    let mut config = original.clone();
    let keep_extruders = rows
        .iter()
        .any(|row| row.key == "extruders_count" && ticked(row));
    if keep_extruders {
        let count = variant_count(edited.0.get("nozzle_diameter"));
        resize_printer_extruders(&mut config, count)?;
    }
    for row in &rows {
        if !ticked(row) || row.key == "extruders_count" {
            continue;
        }
        let key = pure_key(&row.key);
        if let Some(value) = edited.0.get(key) {
            config.0.insert(key.to_owned(), value.clone());
        }
    }
    Ok(config)
}

pub(super) fn resize_printer_extruders(
    config: &mut PresetConfig,
    count: usize,
) -> Result<(), SliceError> {
    use crate::options::{json_deserialize, registry};
    let value = serde_json::to_value(&config.0)
        .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
    let raw_value: RawConfigValue = serde_json::from_value(value)
        .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
    let mut options = json_deserialize::deserialize_preset_config::<crate::SliceOptions>(raw_value)
        .map_err(SliceError::InvalidInput)?;
    options.set_num_extruders(count)?;
    for key in registry::extruder_option_keys()
        .iter()
        .copied()
        .chain(registry::printer_options_with_variant_2().iter().copied())
        .chain([
            "extruder_variant_list",
            "printer_extruder_id",
            "printer_extruder_variant",
        ])
    {
        if let Some(value) = options.values().get(key) {
            let raw = serde_json::from_value(value.clone())
                .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
            config.0.insert(key.to_owned(), raw);
        }
    }
    Ok(())
}
