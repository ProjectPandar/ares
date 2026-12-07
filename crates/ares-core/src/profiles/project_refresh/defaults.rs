use std::collections::BTreeMap;

use super::{keys, preset};
use crate::{
    ProfileKind, ProjectSettings, SliceError,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

pub(in crate::profiles) fn default_preset_fields(
    kind: ProfileKind,
) -> Result<BTreeMap<String, RawConfigValue>, SliceError> {
    let mut fields = BTreeMap::new();
    for key in keys::names(kind) {
        if let Some(value) = keys::default_value(key)? {
            fields.insert(key.to_owned(), value);
        }
    }
    Ok(fields)
}

/// Preset.cpp: source-owned print, filament and printer option membership.
pub(crate) fn preset_owns_option(kind: ProfileKind, key: &str) -> bool {
    keys::names(kind).any(|name| name == key)
}

/// CLI:3167-3200 applies the collection-default keyset for retained project presets.
pub(crate) fn apply_retained_preset_defaults(
    raw: &mut ProjectSettingsRaw,
    selected: Option<&ProjectSettings>,
) -> Result<(), SliceError> {
    let inherited = preset::strings(raw, "inherits_group");
    let filament_count = preset::strings(raw, "filament_settings_id").len();
    let selection = selected.map(|settings| &settings.project.preset);
    for (kind, identity, loaded, slot) in [
        (
            ProfileKind::Machine,
            "printer_settings_id",
            selection.map_or("", |preset| preset.printer_settings_id.0.as_str()),
            filament_count + 1,
        ),
        (
            ProfileKind::Process,
            "print_settings_id",
            selection.map_or("", |preset| preset.print_settings_id.0.as_str()),
            0,
        ),
    ] {
        let names = preset::strings(raw, identity);
        let name = names.first().map(String::as_str).unwrap_or("");
        if !loaded.is_empty() || preset::system_name(name, &inherited, slot).is_empty() {
            continue;
        }
        for key in keys::names(kind) {
            let connection = preset::connection(key);
            if preset::bookkeeping(key)
                || (connection && selected.is_some())
                || (raw.contains_key(key) && !connection)
            {
                continue;
            }
            if let Some(value) = keys::default_value(key)? {
                raw.insert(key.to_owned(), value);
            }
        }
    }
    Ok(())
}
