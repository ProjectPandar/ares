use crate::{
    AmsSyncMode, AmsSyncProject, AmsSyncState, ConfigOverrides, FilamentSlotState, HubAmsDevice,
    MixedSlots, PresetCatalogHandle, ProfileKind, Project, SliceError,
    options::flush_matrix::PreparationContext,
    profiles::project_refresh::{filament, preset},
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

use super::{invalid, presets};

#[derive(Clone, Copy)]
pub(crate) struct HubAmsSync<'a> {
    pub(crate) catalog: &'a PresetCatalogHandle,
    pub(crate) device: &'a HubAmsDevice,
}

impl<'a> crate::SlicerContext<'a> {
    /// Sync from a Hub device after loading the project and its presets.
    #[must_use]
    pub fn with_hub_ams(
        mut self,
        catalog: &'a PresetCatalogHandle,
        device: &'a HubAmsDevice,
    ) -> Self {
        self.hub_ams = Some(HubAmsSync { catalog, device });
        self
    }
}

impl HubAmsSync<'_> {
    pub(crate) fn apply(
        self,
        project: &mut Project,
        preparation: &mut PreparationContext,
    ) -> Result<(), SliceError> {
        self.apply_to_project(project, preparation)
            .map_err(|error| SliceError::HubAms(error.to_string()))
    }

    fn apply_to_project(
        self,
        project: &mut Project,
        preparation: &mut PreparationContext,
    ) -> Result<(), SliceError> {
        let settings = project.settings();
        let raw = &project.documents().project_settings_raw;
        let state = capture(project, raw);
        let result = self.catalog.sync_device_ams_list(
            self.device,
            AmsSyncProject {
                printer: settings.project.preset.printer_settings_id.0.clone(),
                process: settings.project.preset.print_settings_id.0.clone(),
                installed_filaments: state.slots.filaments.clone(),
                state: state.clone(),
                mode: AmsSyncMode::Overwrite,
            },
        )?;
        if result.sync_count == 0 {
            return Ok(());
        }
        let mut updated = raw.clone();
        self.replace_presets(
            &mut updated,
            &state.slots.filaments,
            &result.state.slots.filaments,
        )?;
        store(&mut updated, &result.state);
        project.apply_project_config(updated, &ConfigOverrides::default(), true)?;
        if state.slots.filament_colour != result.state.slots.filament_colour {
            preparation.palette_changed();
        }
        Ok(())
    }

    fn replace_presets(
        self,
        raw: &mut ProjectSettingsRaw,
        previous: &[String],
        selected: &[String],
    ) -> Result<(), SliceError> {
        if previous == selected {
            return Ok(());
        }
        let catalog = self.catalog.catalog();
        let mut replacements = Vec::with_capacity(selected.len());
        let count = selected.len();
        let mut ids = preset::strings(raw, "filament_ids");
        ids.resize(count, String::new());
        for (index, (name, id)) in selected.iter().zip(&mut ids).enumerate() {
            if previous.get(index) == Some(name) {
                replacements.push(None);
                continue;
            }
            let position = catalog
                .selectable_position(ProfileKind::Filament, name)
                .ok_or_else(|| invalid(format!("filament preset '{name}' is missing")))?;
            *id = presets::effective_id(catalog, position)?;
            replacements.push(Some(preset::resolved_preset_config(
                catalog,
                ProfileKind::Filament,
                position,
            )?));
        }
        let baseline = raw.clone();
        filament::apply(
            raw,
            (&baseline, &baseline),
            &mut replacements,
            (&[], &mut [], &mut false),
            (true, false, false, &[]),
        )?;
        raw.insert_strings("filament_ids", &ids);
        Ok(())
    }
}

pub(in crate::profiles) fn slot_state(raw: &ProjectSettingsRaw) -> FilamentSlotState {
    let strings = |key| preset::strings(raw, key);
    let numbers = |key: &str| -> Vec<f64> {
        preset::strings(raw, key)
            .iter()
            .filter_map(|value| value.parse().ok())
            .collect()
    };
    let ints = |key: &str| -> Vec<i32> {
        preset::strings(raw, key)
            .iter()
            .filter_map(|value| value.parse().ok())
            .collect()
    };
    FilamentSlotState {
        filaments: strings("filament_settings_id"),
        flush_multiplier: numbers("flush_multiplier"),
        flush_volumes_vector: numbers("flush_volumes_vector"),
        flush_volumes_matrix: numbers("flush_volumes_matrix"),
        filament_colour: strings("filament_colour"),
        filament_multi_colour: strings("filament_multi_colour"),
        filament_colour_type: strings("filament_colour_type"),
        filament_map: ints("filament_map"),
        filament_nozzle_map: ints("filament_nozzle_map"),
        filament_volume_map: ints("filament_volume_map"),
        mixed: MixedSlots::default(),
    }
}

fn capture(project: &Project, raw: &ProjectSettingsRaw) -> AmsSyncState {
    let object = &project.settings().process.object;
    let strings = |key| raw.contains_key(key).then(|| preset::strings(raw, key));
    let flags = |key| {
        strings(key).map(|values| {
            values
                .iter()
                .map(|value| matches!(value.as_str(), "1" | "true"))
                .collect()
        })
    };
    AmsSyncState {
        slots: FilamentSlotState {
            mixed: project.stored_slots().mixed,
            ..slot_state(raw)
        },
        support_filament: object.support_filament.0,
        support_interface_filament: object.support_interface_filament.0,
        filament_is_mixed: flags("filament_is_mixed"),
        filament_mixed_components: strings("filament_mixed_components"),
        filament_mixed_sublayer_ratios: strings("filament_mixed_sublayer_ratios"),
        filament_mixed_gradient: flags("filament_mixed_gradient"),
        filament_mixed_gradient_range: strings("filament_mixed_gradient_range"),
        filament_mixed_gradient_curve: strings("filament_mixed_gradient_curve"),
        filament_mixed_gradient_per_part: flags("filament_mixed_gradient_per_part"),
    }
}

fn store(raw: &mut ProjectSettingsRaw, state: &AmsSyncState) {
    let slots = &state.slots;
    for (key, values) in [
        ("filament_settings_id", &slots.filaments),
        ("filament_colour", &slots.filament_colour),
        ("filament_multi_colour", &slots.filament_multi_colour),
        ("filament_colour_type", &slots.filament_colour_type),
    ] {
        raw.insert_strings(key, values);
    }
    for (key, values) in [
        ("filament_map", &slots.filament_map),
        ("filament_nozzle_map", &slots.filament_nozzle_map),
        ("filament_volume_map", &slots.filament_volume_map),
    ] {
        store_numbers(raw, key, values);
    }
    for (key, values) in [
        ("flush_multiplier", &slots.flush_multiplier),
        ("flush_volumes_vector", &slots.flush_volumes_vector),
        ("flush_volumes_matrix", &slots.flush_volumes_matrix),
    ] {
        store_numbers(raw, key, values);
    }
    for (key, value) in [
        ("support_filament", state.support_filament),
        (
            "support_interface_filament",
            state.support_interface_filament,
        ),
    ] {
        raw.insert(key.to_owned(), RawConfigValue::Text(value.to_string()));
    }
    for (key, values) in [
        ("filament_is_mixed", &state.filament_is_mixed),
        ("filament_mixed_gradient", &state.filament_mixed_gradient),
        (
            "filament_mixed_gradient_per_part",
            &state.filament_mixed_gradient_per_part,
        ),
    ] {
        if let Some(values) = values {
            raw.insert_strings(
                key,
                &values
                    .iter()
                    .map(|&value| u8::from(value).to_string())
                    .collect::<Vec<_>>(),
            );
        }
    }
    for (key, values) in [
        (
            "filament_mixed_components",
            &state.filament_mixed_components,
        ),
        (
            "filament_mixed_sublayer_ratios",
            &state.filament_mixed_sublayer_ratios,
        ),
        (
            "filament_mixed_gradient_range",
            &state.filament_mixed_gradient_range,
        ),
        (
            "filament_mixed_gradient_curve",
            &state.filament_mixed_gradient_curve,
        ),
    ] {
        if let Some(values) = values {
            raw.insert_strings(key, values);
        }
    }
}

fn store_numbers(raw: &mut ProjectSettingsRaw, key: &str, values: &[impl ToString]) {
    raw.insert_strings(
        key,
        &values.iter().map(ToString::to_string).collect::<Vec<_>>(),
    );
}
