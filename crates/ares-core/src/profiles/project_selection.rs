mod collection;
mod config;
mod explicit;
mod external;
pub(super) use external::filament_name_conversion;
mod groups;
mod loaded;
mod preset_editor;
mod preset_name;
mod preset_save;
mod preset_temperature;
mod project_options;
mod project_presets;
pub use preset_editor::{
    preset_can_delete, preset_config, preset_dirty_options, preset_dirty_options_deep,
    preset_dirty_options_with_count, preset_name_taken, process_config, process_dirty_options,
};
pub use preset_name::{
    PresetDeletePrompt, PresetNameCheck, PresetNameStatus, preset_check_name, preset_delete_prompt,
};
pub use preset_save::{
    PresetSaveOptions, preset_save_as, preset_save_as_with_options, process_save_as,
};
pub use preset_temperature::{preset_temperature_warning, suppress_filament_temperature_warning};
pub(crate) use project_presets::project_embedded_presets;
mod typed;
pub(super) mod variants;

use super::project_refresh::preset::{dirty_keys, strings};
use crate::{
    ProfileKind, Project, SliceError, option_definition,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};
pub use collection::{PresetCollectionState, PresetOutcome, PresetRecord};
pub use config::PresetConfig;
pub(in crate::profiles) use explicit::compose as explicit;
pub(crate) use groups::FullFffGroups;
pub(in crate::profiles) use groups::{
    Selected, cli_different_settings, dirty_options, filament_diff, filament_parent,
    selected_parent,
};
pub use loaded::load_preset_bundle;
pub(crate) use loaded::{LoadedCatalog, loaded_catalog};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct PresetSelection {
    pub process: PresetCollectionState,
    pub printer: PresetCollectionState,
    pub filament: PresetCollectionState,
}

impl PresetSelection {
    pub(crate) fn compose_filament_device_options(
        &self,
        raw: &mut ProjectSettingsRaw,
        names: &[&str],
    ) -> Result<(), SliceError> {
        let filament = &self.filament;
        let configs = names
            .iter()
            .map(|name| {
                if *name == filament.selected.name {
                    return Some(&filament.edited.config.0);
                }
                filament
                    .records
                    .iter()
                    .find(|record| record.name == *name)
                    .map(|record| &record.config.0)
            })
            .collect::<Option<Vec<_>>>();
        if let Some(configs) = configs {
            super::set_filament_dev_options(raw, configs.into_iter().map(Some), None)?;
        }
        Ok(())
    }
}

// PresetBundle.cpp:6158-6365: ordinary FFF metadata split and single-filament Always. Also returns whether the
// machine took `thumbnails` from its base: the load rewrote the project's text (PrintConfig.cpp:10046-10073) before
// that refresh replaced it (Preset.cpp:1106-1113), so the base's text is retained.
pub(super) fn refresh(
    catalog: &LoadedCatalog,
    project: &Project,
    raw: &ProjectSettingsRaw,
    filename: &str,
    file_version: Option<&str>,
) -> Result<(ProjectSettingsRaw, PresetSelection, bool), SliceError> {
    let filament_count = strings(raw, "filament_colour").len();
    if filament_count == 0 {
        return Err(SliceError::InvalidInput(
            "Always selection requires at least one filament".to_owned(),
        ));
    }
    if strings(raw, "printer_technology")
        .first()
        .is_some_and(|value| value != "FFF")
    {
        return Err(SliceError::InvalidInput(
            "Always selection requires an ordinary FFF project".to_owned(),
        ));
    }
    let inherited = crate::profiles::SystemNames::from_raw(raw)?;
    let machine_conditions = strings(raw, "compatible_machine_expression_group");
    let process_conditions = strings(raw, "compatible_process_expression_group");
    let differences = strings(raw, "different_settings_to_system");
    let filament_ids = strings(raw, "filament_ids");
    let print_compatible = strings(raw, "print_compatible_printers");
    let mut combined = raw.clone();
    if filament_count == 1 {
        combined.insert_strings("filament_self_index", &[]);
    }
    let mut variant_values = strings(raw, "filament_extruder_variant");
    if variant_values.len() < filament_count {
        variant_values.resize(filament_count, "Direct Drive Standard".to_owned());
        combined.insert_strings("filament_extruder_variant", &variant_values);
    }
    let version = file_version
        .or(project.documents().preset_file_version.as_deref())
        .unwrap_or("0.0.0.0");
    let mut retained_thumbnails = false;
    let mut load = |kind, slot: usize| {
        for (key, values, index) in [
            ("inherits", inherited.group(), slot),
            ("compatible_printers_condition", &machine_conditions, slot),
            (
                "compatible_prints_condition",
                &process_conditions,
                slot.saturating_sub(1),
            ),
        ] {
            combined.insert(
                key.to_owned(),
                RawConfigValue::Text(values.get(index).cloned().unwrap_or_default()),
            );
        }
        if kind == ProfileKind::Filament {
            external::convert_single_filament_preset_name(raw, &mut combined, inherited.slot(slot));
        }
        combined.insert_strings(
            "compatible_printers",
            if kind == ProfileKind::Process {
                &print_compatible
            } else {
                &[]
            },
        );
        let mut collection = catalog.collection(kind)?.clone();
        let mut protected = dirty_keys(&differences, slot)?;
        protected.extend(
            [
                "inherits",
                "print_settings_id",
                "filament_settings_id",
                "printer_settings_id",
            ]
            .map(str::to_owned),
        );
        let (config, refreshed) = collection.materialize(&combined, &protected)?;
        if kind == ProfileKind::Machine {
            retained_thumbnails = refreshed && !protected.contains("thumbnails");
        }
        let filament_id = if kind == ProfileKind::Filament {
            filament_ids.first().map_or("", String::as_str)
        } else {
            ""
        };
        collection.select(collection::SelectionArgs {
            config,
            filename,
            project_version: version,
            filament_id,
            select: collection::LoadAndSelect::Always,
        })
    };
    let process = load(ProfileKind::Process, 0)?;
    let printer = load(ProfileKind::Machine, filament_count + 1)?;
    let filament_states = if filament_count == 1 {
        let state = load(ProfileKind::Filament, 1)?;
        drop(load);
        vec![state]
    } else {
        drop(load);
        external::load_external_filaments(external::ExternalFilamentArgs {
            catalog,
            source: &combined,
            filament_ids: &filament_ids,
            inherited: inherited.group(),
            machine_conditions: &machine_conditions,
            process_conditions: &process_conditions,
            differences: &differences,
            filament_count,
            filename,
            version,
        })?
    };
    let selection = PresetSelection {
        process,
        printer,
        filament: filament_states[0].clone(),
    };
    let mut result = raw.clone();
    // full_fff_config starts from FullPrintConfig::defaults() (PresetBundle.cpp:5535-5536): a stored key
    // that neither a preset collection (Preset.cpp:1090-1105; PresetBundle.cpp:485-489) nor the project
    // config (6436) loads keeps only its default. The AMS counts come back from the project (6273-6276, 5842).
    for (key, _) in raw.entries() {
        if key != "extruder_ams_count"
            && !groups::PROJECT_OPTIONS.contains(&key.as_str())
            && ![
                ProfileKind::Process,
                ProfileKind::Machine,
                ProfileKind::Filament,
            ]
            .into_iter()
            .any(|kind| super::preset_owns_option(kind, key))
        {
            if let Some(value) = super::project_refresh::keys::full_config_value(key)? {
                result.insert(key.clone(), value);
            } else {
                result.remove(key);
            }
        }
    }
    super::full_fff_config::full_fff_config(
        &mut result,
        &selection.process,
        &selection.printer,
        &filament_states,
    )?;
    project_options::normalize_filament_options(
        raw,
        &mut result,
        &selection.printer.edited.config,
        filament_states.len(),
    );
    for (kind, state) in [
        (ProfileKind::Process, &selection.process),
        (ProfileKind::Machine, &selection.printer),
    ] {
        result.insert(
            collection::identity(kind).to_owned(),
            RawConfigValue::Text(state.selected.name.clone()),
        );
    }
    result.insert_strings(
        "filament_settings_id",
        &filament_states
            .iter()
            .map(|state| state.selected.name.clone())
            .collect::<Vec<_>>(),
    );
    // sync_loaded_project_filament_config (Plater.cpp:8927-8937), which the plater runs on the
    // loaded project config (Plater.cpp:9755).
    let colours = strings(raw, "filament_colour");
    let mut multi = strings(raw, "filament_multi_colour");
    multi.resize(colours.len(), String::new());
    for (entry, colour) in multi.iter_mut().zip(&colours) {
        if entry.split(' ').next() != Some(colour.as_str()) {
            entry.clone_from(colour);
        }
    }
    result.insert_strings("filament_multi_colour", &multi);
    // The same sync sizes the filament maps to the filament count, a missing map starting from its
    // default (Plater.cpp:8911-8926).
    for (key, fill) in [
        ("filament_map", "1"),
        ("filament_nozzle_map", "0"),
        ("filament_volume_map", "0"),
    ] {
        let mut values = if raw.contains_key(key) {
            strings(raw, key)
        } else {
            vec![
                option_definition(key)
                    .expect("registered filament map")
                    .default_wire_value
                    .to_owned(),
            ]
        };
        if values.len() != colours.len() {
            values.resize(colours.len(), fill.to_owned());
            result.insert_strings(key, &values);
        }
    }
    // The same sync clears the saved Filament Track Switch flags, which only live device sync sets
    // (Plater.cpp:8952-8958).
    for key in ["has_filament_switcher", "enable_filament_dynamic_map"] {
        result.insert(key.to_owned(), RawConfigValue::Text("0".to_owned()));
    }
    Ok((result, selection, retained_thumbnails))
}
