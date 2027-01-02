mod collection;
pub(in crate::profiles) use collection::embedded_config;
mod config;
mod explicit;
mod external;
pub(super) use external::filament_name_conversion;
mod groups;
mod loaded;
mod new_tools;
mod preset_create;
pub use new_tools::add_process_columns_for_new_tools;
mod preset_delete_replacement;
pub(in crate::profiles) mod preset_editor;
mod preset_name;
mod preset_save;
pub(in crate::profiles) use preset_editor::spec;
pub(in crate::profiles) use preset_save::SavedDocument;
pub(in crate::profiles) use preset_save::saved_document_bytes;
mod preset_temperature;
mod preset_transfer;
mod project_options;
pub(in crate::profiles) use groups::project_options;
mod project_presets;
pub use preset_create::{
    CloneFilamentPresetsRequest, CloneFilamentPresetsResult, ClonePresetsResult,
    CreatePrinterPresetsRequest, CreatePrinterPresetsResult, CustomFilament, FilamentBaseChoice,
    FilamentCloneRow, FilamentCloneRowResult, FilamentCreateChoices, FilamentCreateInput,
    FilamentCreatePlan, FilamentEditGroup, FilamentEditInfo, FilamentIdEntry, GeneratedPreset,
    PRINTER_NAME_EXISTS_MESSAGE, PrinterCreateChoice, PrinterCreateChoices, PrinterCreateInput,
    PrinterCreateOptions, PrinterCreatePlan, PrinterFilamentChoice, PrinterPage2Choices,
    PrinterPage2Model, PrinterPage2Presets, PrinterPresetRow, SystemPresetRefusal, all_digits,
    clone_presets_for_filament, create_printer_presets, filament_alias_exists,
    filament_blocked_keys, filament_create_choices, filament_create_id, filament_create_id_step,
    filament_create_name, filament_create_plan, filament_edit_groups, filament_vendors_sorted,
    generate_process_presets_data, printer_create_choices, printer_create_filament_failed_message,
    printer_create_missing_filament_message, printer_create_missing_process_message,
    printer_create_name_exists, printer_create_options, printer_create_plan,
    printer_create_process_failed_message, printer_page2_choices, printer_page2_presets,
    remove_special_key, update_custom_filaments,
};
mod self_index;
pub use preset_editor::{
    PresetRef, preset_can_delete, preset_config, preset_dirty_options, preset_dirty_options_deep,
    preset_dirty_options_with_count, preset_name_taken, process_config, process_dirty_options,
};
pub use preset_name::{
    PresetDeletePrompt, PresetInfo, PresetNameCheck, PresetNameContext, PresetNameStatus,
    preset_check_name, preset_delete_prompt, preset_info,
};
pub(in crate::profiles) use preset_save::preset_export_document;
pub use preset_save::{
    PresetSaveOptions, preset_save_as, preset_save_as_with_options, process_save_as,
    process_save_as_with_options,
};
pub use preset_temperature::preset_temperature_warning;
pub use preset_transfer::{
    NO_TRANSFER_VARIANT_MESSAGE, PROJECT_UNSAVED_QUESTION, PresetChangeRow, PresetTransfer,
    ProjectPresetPrompt, RowVariant, SAVE_PRESET_CHOICE_KEY, SAVE_PROJECT_CHOICE_KEY,
    TransferSwitch, TransferTarget, UnsavedAction, UnsavedLeave, preset_change_rows,
    preset_keep_config, preset_saved_config, preset_transfer, project_preset_prompt,
    remembered_preset_action, save_needs_name_dialog, unsaved_header,
};
pub(crate) use project_presets::project_embedded_presets;
pub(crate) use self_index::number_filament_columns;
mod typed;
pub(super) mod variants;

use super::project_refresh::preset::{dirty_keys, strings};
use crate::{
    ProfileKind, Project, SliceError, option_definition,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};
pub use collection::{PresetCollectionState, PresetOutcome, PresetRecord};
pub(in crate::profiles) use collection::{filament_id as published_filament_id, load_config};
pub use config::PresetConfig;
pub(in crate::profiles) use explicit::compose as explicit;
pub(in crate::profiles) use explicit::with_names;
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
    #[serde(skip)]
    pub filaments: Vec<PresetCollectionState>,
}

impl PresetSelection {
    pub(crate) fn sync_filament_selectors(&mut self, raw: &ProjectSettingsRaw) {
        for key in crate::options::PHYSICAL_KEYS
            .into_iter()
            .chain(crate::options::FEATURE_KEYS)
        {
            match raw.get(key) {
                Some(value) => {
                    self.process
                        .edited
                        .config
                        .0
                        .insert(key.to_owned(), value.clone());
                }
                None => {
                    self.process.edited.config.0.remove(key);
                }
            }
        }
    }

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
            super::set_filament_dev_options(raw, configs.iter().map(|config| Some(*config)), None)?;
            if configs.len() > 1 {
                super::project_refresh::filament_dev::store_counts(raw, &configs)?;
            }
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
    filename: Option<&str>,
    file_version: Option<&str>,
    reset_embedded: bool,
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
    let mut collections = catalog.collections()?.clone();
    if reset_embedded {
        for collection in &mut collections {
            collection.remove_catalog_project_presets(&catalog.catalog);
        }
    }
    for collection in &mut collections {
        collection.load_project_embedded_presets(&project.documents().project_presets)?;
    }
    let slot_presets = external::filament_slot_presets(
        &collections[ProfileKind::Filament as usize],
        &combined,
        inherited.group(),
        filament_count,
    );
    let splitter = crate::profiles::project_refresh::FilamentDevValueSplitter::new(
        &mut combined,
        &slot_presets,
    )?;
    drop(slot_presets);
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
        if kind == ProfileKind::Process && !print_compatible.is_empty() {
            combined.insert_strings("compatible_printers", &print_compatible);
        } else {
            combined.remove("compatible_printers");
            combined.remove("compatible_prints");
        }
        let mut collection = collections[kind as usize].clone();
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
        let materialized_project = if kind == ProfileKind::Filament {
            let mut slot_project = combined.clone();
            crate::profiles::project_refresh::filament_dev::split_project_slot(
                &mut slot_project,
                &splitter,
                &combined,
                0,
            )?;
            Some(slot_project)
        } else {
            None
        };
        let (config, refreshed) = collection.materialize(
            materialized_project.as_ref().unwrap_or(&combined),
            &protected,
        )?;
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
            preserve_compatible: kind == ProfileKind::Filament
                || (kind == ProfileKind::Process && print_compatible.is_empty()),
        })
    };
    let mut process = load(ProfileKind::Process, 0)?;
    let printer = load(ProfileKind::Machine, filament_count + 1)?;
    if print_compatible.is_empty()
        && process.dirty
        && !process_compatible_with_printer(&process.edited.config, &printer.selected)
    {
        process.edited.config.0.insert(
            "compatible_printers".to_owned(),
            RawConfigValue::List(Vec::new()),
        );
    }
    let filament_states = if filament_count == 1 {
        let state = load(ProfileKind::Filament, 1)?;
        drop(load);
        vec![state]
    } else {
        drop(load);
        external::load_external_filaments(external::ExternalFilamentArgs {
            collection: collections[ProfileKind::Filament as usize].clone(),
            source: &combined,
            filament_ids: &filament_ids,
            inherited: inherited.group(),
            machine_conditions: &machine_conditions,
            process_conditions: &process_conditions,
            differences: &differences,
            filament_count,
            filename,
            version,
            splitter: &splitter,
        })?
    };
    let selection = PresetSelection {
        process,
        printer,
        filament: filament_states[0].clone(),
        filaments: filament_states.clone(),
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
    for (key, value) in groups::project_options(raw).entries() {
        result.insert(key.clone(), value.clone());
    }
    let cleaned: Vec<String> = result
        .entries()
        .filter_map(|(key, _)| {
            let definition = option_definition(key)?;
            let special = groups::PROJECT_OPTIONS.contains(&key.as_str())
                || [
                    "extruder_ams_count",
                    "extruder_nozzle_stats",
                    "different_settings_to_system",
                    "inherits_group",
                    "compatible_machine_expression_group",
                    "compatible_process_expression_group",
                    "print_compatible_printers",
                    "filament_self_index",
                    "filament_settings_id",
                    "print_settings_id",
                    "printer_settings_id",
                    "filament_extruder_variant",
                    "filament_ids",
                ]
                .contains(&key.as_str())
                || [
                    ProfileKind::Process,
                    ProfileKind::Machine,
                    ProfileKind::Filament,
                ]
                .into_iter()
                .any(|kind| super::preset_owns_option(kind, key));
            (!definition.full_config_default && !special).then(|| key.clone())
        })
        .collect();
    for key in cleaned {
        result.remove(&key);
    }
    project_options::normalize_filament_options(
        raw,
        &mut result,
        &selection.printer.edited.config,
        filament_states.len(),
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

fn process_compatible_with_printer(process: &PresetConfig, printer: &PresetRecord) -> bool {
    let list = strings(&process.0, "compatible_printers");
    let condition = process.string("compatible_printers_condition");
    let parent = printer.config.string("inherits");
    let mut printer_config = crate::profiles::compatible::raw_expression_config(&printer.config.0);
    use crate::project_slice::gcode_emit::value::Value;
    printer_config.insert("printer_preset", Value::String(printer.name.clone()));
    if let Some(Value::List(diameters)) = printer_config.get("nozzle_diameter") {
        printer_config.insert("num_extruders", Value::Integer(diameters.len() as i64));
    }
    crate::profiles::compatible::printer_rule_matches(
        &condition,
        Some(&list),
        &crate::profiles::compatible::PrinterRule {
            name: &printer.name,
            is_system: printer.system,
            inherits: (!parent.is_empty()).then_some(parent.as_str()),
            config: &printer_config,
        },
        false,
    )
    .unwrap_or(true)
}
