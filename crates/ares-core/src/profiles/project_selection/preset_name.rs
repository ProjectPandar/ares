use serde::Serialize;

use super::super::project_selection::loaded::loaded_catalog;
use super::preset_editor::spec;
use crate::SliceError;

/// `SavePresetDialog.cpp:202-293` `PresetNameStatus`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PresetNameStatus {
    Valid,
    Warning,
    Invalid,
}

#[derive(Clone, Debug, Serialize)]
pub struct PresetNameCheck {
    pub status: PresetNameStatus,
    pub message: String,
    pub overwrite: bool,
    pub project_embedded: bool,
}

fn invalid(message: impl Into<String>) -> SliceError {
    SliceError::InvalidInput(message.into())
}

pub(super) fn check_name(
    loaded: &super::super::project_selection::loaded::LoadedCatalog,
    spec: &super::preset_editor::Spec,
    name: &str,
    selected: Option<&str>,
) -> PresetNameCheck {
    let result = |status, message: String, overwrite, project_embedded| PresetNameCheck {
        status,
        message,
        overwrite,
        project_embedded,
    };
    const SYMBOLS: &str = "<>[]:/\\|?*\"";
    if name.contains(|c: char| SYMBOLS.contains(c)) {
        return result(
            PresetNameStatus::Invalid,
            format!("Name is invalid;\nillegal characters: {SYMBOLS}"),
            false,
            false,
        );
    }
    if name.contains(" (modified)") {
        return result(
            PresetNameStatus::Invalid,
            "Name is invalid;\nillegal suffix:\n\t (modified)".to_owned(),
            false,
            false,
        );
    }
    if matches!(
        name,
        "Default Setting" | "Default Filament" | "Default Printer"
    ) {
        return result(
            PresetNameStatus::Invalid,
            "Name is unavailable.".to_owned(),
            false,
            false,
        );
    }
    let existing = loaded.catalog.existing_preset(spec.kind, name);
    if let Some((system, project_embedded)) = existing {
        if system {
            return result(
                PresetNameStatus::Invalid,
                "Overwriting a system profile is not allowed.".to_owned(),
                false,
                project_embedded,
            );
        }
        if name != selected.unwrap_or_default() {
            return result(
                PresetNameStatus::Warning,
                format!(
                    "Preset \"{name}\" already exists.\nPlease note that saving will overwrite the current preset."
                ),
                true,
                project_embedded,
            );
        }
    }
    if name.is_empty() {
        return result(
            PresetNameStatus::Invalid,
            "The name field is not allowed to be empty.".to_owned(),
            false,
            false,
        );
    }
    if name.bytes().any(|c| c < 0x20 || c == 0x7f) {
        return result(
            PresetNameStatus::Invalid,
            "Name is invalid;\ncontrol characters are not allowed.".to_owned(),
            false,
            false,
        );
    }
    let base = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches(' ');
    let base = base.to_ascii_uppercase();
    const RESERVED: &[&str] = &[
        "CON", "PRN", "AUX", "NUL", "COM0", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7",
        "COM8", "COM9", "LPT0", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8",
        "LPT9",
    ];
    if RESERVED.contains(&base.as_str()) {
        return result(
            PresetNameStatus::Invalid,
            "The name is a reserved system name.".to_owned(),
            false,
            false,
        );
    }
    let utf16_units: usize = name
        .bytes()
        .filter(|byte| byte & 0xc0 != 0x80)
        .map(|byte| if byte >= 0xf0 { 2 } else { 1 })
        .sum();
    if name.len() > 230 || utf16_units > 150 {
        return result(
            PresetNameStatus::Invalid,
            "The name is too long.".to_owned(),
            false,
            false,
        );
    }
    if name.starts_with(' ') {
        return result(
            PresetNameStatus::Invalid,
            "The name is not allowed to start with a space.".to_owned(),
            false,
            false,
        );
    }
    if name.ends_with(' ') {
        return result(
            PresetNameStatus::Invalid,
            "The name is not allowed to end with a space.".to_owned(),
            false,
            false,
        );
    }
    if loaded.catalog.alias_taken(spec.kind, name) {
        return result(
            PresetNameStatus::Invalid,
            "The name cannot be the same as a preset alias name.".to_owned(),
            false,
            false,
        );
    }
    let (overwrite, project_embedded) =
        existing.map_or((false, false), |(system, project)| (!system, project));
    result(
        PresetNameStatus::Valid,
        String::new(),
        overwrite,
        project_embedded,
    )
}

/// SavePresetDialog name validation for the selected preset (`selected` is
/// the current preset name, which turns an overwrite into a valid save).
pub fn preset_check_name(
    catalog_json: &str,
    kind: &str,
    name: &str,
    selected: Option<&str>,
) -> Result<PresetNameCheck, SliceError> {
    let spec = spec(kind)?;
    let loaded = loaded_catalog(catalog_json)?;
    Ok(check_name(&loaded, &spec, name, selected))
}

pub(super) fn require_valid_name(
    loaded: &super::super::project_selection::loaded::LoadedCatalog,
    spec: &super::preset_editor::Spec,
    name: &str,
    selected: &str,
    overwrite: bool,
) -> Result<PresetNameCheck, SliceError> {
    let check = check_name(loaded, spec, name, Some(selected));
    match check.status {
        PresetNameStatus::Invalid => Err(invalid(check.message)),
        PresetNameStatus::Warning if !overwrite => Err(invalid(check.message)),
        _ => Ok(check),
    }
}
