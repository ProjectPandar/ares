use crate::{ProfileKind, ProjectSettings, SliceError, project::raw_settings::ProjectSettingsRaw};

use super::{ProjectPresetPolicy, ProjectPresetRefresh, keys, preset};

#[derive(Clone, Copy)]
pub(crate) enum RetainedConnectionFields {
    Reset,
    Preserve,
}

impl RetainedConnectionFields {
    pub(crate) fn apply_defaults(self, raw: &mut ProjectSettingsRaw) -> Result<(), SliceError> {
        apply_retained_defaults(raw, None, self, (false, false))
    }
}

pub(crate) fn apply_retained_preset_defaults(
    raw: &mut ProjectSettingsRaw,
    selected: Option<(&ProjectSettings, Option<ProjectPresetRefresh<'_>>)>,
    loaded_files: (bool, bool),
) -> Result<(), SliceError> {
    apply_retained_defaults(raw, selected, RetainedConnectionFields::Reset, loaded_files)
}

/// CLI:3167-3200 applies the collection-default keyset for retained project presets.
fn apply_retained_defaults(
    raw: &mut ProjectSettingsRaw,
    selected: Option<(&ProjectSettings, Option<ProjectPresetRefresh<'_>>)>,
    connection_fields: RetainedConnectionFields,
    (machine_file, process_file): (bool, bool),
) -> Result<(), SliceError> {
    let inherited = preset::SystemNames::from_raw(raw)?;
    let filament_count = preset::strings(raw, "filament_settings_id").len();
    let selection = selected.map(|(settings, _)| &settings.project.preset);
    let staged = selected
        .and_then(|(_, refresh)| refresh)
        .filter(|refresh| matches!(refresh.policy, ProjectPresetPolicy::Cli { uptodate: true }))
        .map(ProjectPresetRefresh::lookup);
    for (kind, identity, loaded, slot, file_present) in [
        (
            ProfileKind::Machine,
            "printer_settings_id",
            selection.map_or("", |preset| preset.printer_settings_id.0.as_str()),
            filament_count + 1,
            machine_file,
        ),
        (
            ProfileKind::Process,
            "print_settings_id",
            selection.map_or("", |preset| preset.print_settings_id.0.as_str()),
            0,
            process_file,
        ),
    ] {
        let names = preset::strings(raw, identity);
        let name = names.first().map(String::as_str).unwrap_or("");
        // CLI:3197–3200 bypasses the catalog/default merge for either a
        // replacement or an already staged Native file of this kind.
        if file_present
            || !loaded.is_empty()
            || staged.is_some_and(|lookup| lookup.native_file_name(kind, slot).is_some())
            || if kind == ProfileKind::Machine {
                inherited.printer(name)
            } else {
                inherited.process(name)
            }
            .is_empty()
        {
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
