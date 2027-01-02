//! Open-time warning for project presets not present in the installed catalog
//! (`Plater.cpp:9590-9622`, `PresetBundle.cpp:3356-3420`, `Preset.cpp:2999-3040`).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::ProfileKind;
use super::catalog::Catalog;
use super::project_refresh::preset::{is_gcode_key, strings};
use super::project_selection::loaded_catalog;
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};
use crate::{Project, SliceError};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectPresetWarningKind {
    ModifiedGcode,
    CustomizedPresets,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectPresetWarning {
    pub kind: ProjectPresetWarningKind,
    pub names: Vec<String>,
}

fn resized(mut values: Vec<String>, length: usize) -> Vec<String> {
    values.resize(length, String::new());
    values
}

fn validate_preset(catalog: &Catalog, kind: ProfileKind, name: &str, inherit: &str) -> bool {
    if catalog.trusted_preset(kind, name) {
        return true;
    }
    !inherit.is_empty() && catalog.trusted_preset(kind, inherit)
}

/// The presets of an opened file against the installed ones; a published file has no presets of its own.
pub(crate) fn project_preset_warning(
    project: &Project,
    catalog_json: &str,
) -> Result<Option<ProjectPresetWarning>, SliceError> {
    let documents = project.documents();
    let published = documents
        .model_metadata
        .get("orca_published")
        .is_some_and(|value| value == "1");
    if published {
        return Ok(None);
    }
    validate_project_presets(
        &documents.project_settings_raw,
        &loaded_catalog(catalog_json)?.catalog,
    )
}

fn validate_project_presets(
    settings: &ProjectSettingsRaw,
    catalog: &Catalog,
) -> Result<Option<ProjectPresetWarning>, SliceError> {
    let filament_count = settings
        .get("filament_diameter")
        .map_or(1, RawConfigValue::len);
    let columns = filament_count + 2;
    let inherits = resized(strings(settings, "inherits_group"), columns);
    let different = resized(strings(settings, "different_settings_to_system"), columns);
    let filament_names = resized(strings(settings, "filament_settings_id"), filament_count);
    let printer_name = strings(settings, "printer_settings_id")
        .into_iter()
        .next()
        .unwrap_or_default();

    let mut customized = BTreeSet::new();
    if !validate_preset(
        catalog,
        ProfileKind::Machine,
        &printer_name,
        &inherits[filament_count + 1],
    ) {
        customized.insert(printer_name);
    }
    for (index, name) in filament_names.iter().enumerate() {
        if name.is_empty() {
            continue;
        }
        if !validate_preset(catalog, ProfileKind::Filament, name, &inherits[index + 1]) {
            customized.insert(name.clone());
        }
    }
    if !customized.is_empty() {
        return Ok(Some(ProjectPresetWarning {
            kind: ProjectPresetWarningKind::CustomizedPresets,
            names: customized.into_iter().collect(),
        }));
    }

    let mut modified = BTreeSet::new();
    for column in different.iter().take(filament_count).skip(1) {
        if column.is_empty() {
            continue;
        }
        let (keys, _) =
            crate::options::model_config_deserialize::wire::decode_string_vector_prefix(column);
        for key in keys {
            if is_gcode_key(&key) {
                modified.insert(key);
            }
        }
    }
    if !modified.is_empty() {
        return Ok(Some(ProjectPresetWarning {
            kind: ProjectPresetWarningKind::ModifiedGcode,
            names: modified.into_iter().collect(),
        }));
    }
    Ok(None)
}
