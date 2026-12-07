use crate::{ProfileKind, ProjectSettings, SliceError, project::raw_settings::ProjectSettingsRaw};

use super::{keys, preset};

#[derive(Clone, Copy)]
pub(crate) enum RetainedConnectionFields {
    Reset,
    Preserve,
}

impl RetainedConnectionFields {
    pub(crate) fn apply_defaults(self, raw: &mut ProjectSettingsRaw) -> Result<(), SliceError> {
        apply_retained_defaults(raw, None, self)
    }
}

pub(crate) fn apply_retained_preset_defaults(
    raw: &mut ProjectSettingsRaw,
    selected: Option<&ProjectSettings>,
) -> Result<(), SliceError> {
    apply_retained_defaults(raw, selected, RetainedConnectionFields::Reset)
}

/// CLI:3167-3200 applies the collection-default keyset for retained project presets.
fn apply_retained_defaults(
    raw: &mut ProjectSettingsRaw,
    selected: Option<&ProjectSettings>,
    connection_fields: RetainedConnectionFields,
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
            // Preset.cpp:1090–1118 leaves these fields out of the key list returned to the CLI.
            if preset::bookkeeping(key)
                || (connection
                    && (selected.is_some()
                        || matches!(connection_fields, RetainedConnectionFields::Preserve)))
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
