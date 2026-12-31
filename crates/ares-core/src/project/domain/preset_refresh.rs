use super::Project;
use crate::{
    ConfigOverrides, SliceError,
    options::json_deserialize::with_overrides::{
        deserialize_config_values_with_overrides, deserialize_refreshed_config_with_overrides,
    },
    project::raw_settings::ProjectSettingsRaw,
};

impl Project {
    /// `OrcaSlicer.cpp:6992-7045`: the command line replaces the AMS counts of every
    /// multi-nozzle automatic-map plate with `1#0|4#1` per nozzle.
    pub(crate) fn prepare_cli_extruder_ams_counts(&mut self, extruder_count: usize) {
        crate::options::filament_map_recommend::prepare_multi_extruder_cli_defaults(
            &mut self.settings,
            extruder_count,
        );
    }

    /// `UpdateAMSCount` (`Plater.cpp:1526-1539`): the window slices a project without stored AMS
    /// counts with the two empty tables of its sidebar.
    pub(crate) fn prepare_window_ams_counts(&mut self) {
        let counts = &mut self.settings.project.gcode.extruder_ams_count.0;
        if counts.iter().all(String::is_empty) {
            *counts = crate::profiles::window_ams_counts().to_vec();
        }
    }

    pub fn preset_selection(&self) -> Option<&crate::profiles::PresetSelection> {
        self.documents.preset_selection.as_deref()
    }

    pub(crate) fn apply_project_preset_selection(
        &mut self,
        raw: ProjectSettingsRaw,
        selection: crate::profiles::PresetSelection,
        overrides: &ConfigOverrides,
        retained_thumbnails: bool,
    ) -> Result<(), SliceError> {
        self.documents.config_composer = super::documents::ConfigComposer::FullFffConfig;
        self.apply_project_preset_refresh(raw, overrides, retained_thumbnails)?;
        crate::profiles::FullFffGroups::store(&mut self.documents.project_settings_raw);
        self.documents.preset_selection = Some(std::sync::Arc::new(selection));
        Ok(())
    }

    /// The explicit plater selection's config is full_fff_config's.
    pub(crate) fn compose_as_full_fff_config(&mut self) {
        self.documents.config_composer = super::documents::ConfigComposer::FullFffConfig;
    }

    pub(crate) fn apply_project_preset_refresh(
        &mut self,
        raw: ProjectSettingsRaw,
        overrides: &ConfigOverrides,
        retained_thumbnails: bool,
    ) -> Result<(), SliceError> {
        self.apply_project_config(raw, overrides, retained_thumbnails)?;
        self.initialize_cli_loaded_project_config(self.cli_filament_count());
        Ok(())
    }

    /// Applies raw project overrides onto this project's current settings.
    pub(crate) fn apply_overrides(
        &mut self,
        overrides: &ConfigOverrides,
    ) -> Result<(), SliceError> {
        let raw = self.documents.project_settings_raw.clone();
        self.apply_project_config(raw, overrides, false)
    }

    pub(crate) fn apply_project_config(
        &mut self,
        raw: ProjectSettingsRaw,
        overrides: &ConfigOverrides,
        retained_thumbnails: bool,
    ) -> Result<(), SliceError> {
        self.apply_project_config_with_legacy_overrides(
            raw,
            overrides,
            overrides,
            retained_thumbnails,
        )
    }

    pub(crate) fn apply_project_config_with_legacy_overrides(
        &mut self,
        mut raw: ProjectSettingsRaw,
        overrides: &ConfigOverrides,
        legacy_overrides: &ConfigOverrides,
        retained_thumbnails: bool,
    ) -> Result<(), SliceError> {
        // Upstream order (`OrcaSlicer.cpp:4168,4226`): the recording
        // override apply runs inside `materialize_with_overrides`, after
        // the clone completes its defaults.
        let materialized = raw.materialize_with_overrides(overrides, |raw| {
            // `set_deserialize` legacy rewriting (`Config.cpp:577-579`),
            // then the wire-shape normalization of `store_bound` today.
            raw.handle_legacy_after_overrides(legacy_overrides);
            raw.normalize_wire_vector_shapes()
                .map_err(SliceError::InvalidInput)
        })?;
        self.store_bound_project_config(
            raw,
            materialized,
            legacy_overrides,
            retained_thumbnails && !overrides.contains_key("thumbnails"),
        )
    }

    fn store_bound_project_config(
        &mut self,
        raw: ProjectSettingsRaw,
        mut materialized_raw: ProjectSettingsRaw,
        legacy_overrides: &ConfigOverrides,
        retained_thumbnails: bool,
    ) -> Result<(), SliceError> {
        let mut raw = raw;
        let composed = raw.get("pellet_flow_coefficient").is_some();
        // The refresh regeneration (`OrcaSlicer.cpp:3516-3548`) runs only
        // inside the preset-merge block; without a composed filament preset
        // the load rule applies instead (`PresetBundle.cpp:6230-6237`).
        let self_index_rule = if composed {
            crate::project::raw_settings::SelfIndexRule::Refresh
        } else {
            crate::project::raw_settings::SelfIndexRule::PresetBundleLoad
        };
        if let Some(event) = raw.normalize_preset_filament_config(self_index_rule)? {
            self.push_saved_load_preset(event);
        }
        let variant_filament_count = raw.decoded_vector_len("filament_diameter");
        if variant_filament_count > 0 {
            raw.ensure_filament_variant_columns(variant_filament_count);
            materialized_raw.ensure_filament_variant_columns(variant_filament_count);
        } // CLI:3193 copies the preset scalar after JSON-load composite conversion.
        let input = materialized_raw.into_object();
        self.settings = if retained_thumbnails {
            deserialize_config_values_with_overrides(input, legacy_overrides)
        } else {
            deserialize_refreshed_config_with_overrides(input, legacy_overrides)
        }
        .map_err(|error| {
            SliceError::InvalidInput(format!("refreshed project settings are invalid: {error}"))
        })?
        .resolve();
        self.documents.project_settings_raw = raw;
        self.apply_legacy_bbl_wrapping_disable();
        Ok(())
    }
}
