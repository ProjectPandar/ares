use super::Project;
use crate::{
    ConfigOverrides, PresetCatalogHandle, SliceError,
    options::json_deserialize::{deserialize_config_values, deserialize_refreshed_config},
    project::raw_settings::ProjectSettingsRaw,
};

impl Project {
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
        self.apply_project_preset_refresh(raw, overrides, retained_thumbnails)?;
        crate::profiles::FullFffGroups::store(&mut self.documents.project_settings_raw);
        self.documents.preset_selection = Some(std::sync::Arc::new(selection));
        self.documents.config_composer = super::documents::ConfigComposer::FullFffConfig;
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
        self.initialize_cli_loaded_project_config(self.cli_filament_count(), true);
        Ok(())
    }

    pub(crate) fn apply_retained_filament_catalog(
        &mut self,
        catalog: &PresetCatalogHandle,
    ) -> Result<(), SliceError> {
        let embedded = &self.documents.project_settings_raw;
        let raw = catalog.refresh_direct_filaments(embedded)?;
        if raw != *embedded {
            // CLI:3736-3772 copies bound options without rebinding the saved
            // dirty columns: no override apply and no legacy pass on this
            // route, only the wire-shape normalization below.
            let mut raw = raw;
            let materialized =
                raw.materialize_with_overrides(&ConfigOverrides::empty(), |raw| {
                    raw.normalize_wire_vector_shapes()
                        .map_err(SliceError::InvalidInput)
                })?;
            self.store_bound_project_config(raw, materialized, false)?;
        }
        Ok(())
    }

    pub(crate) fn apply_project_config(
        &mut self,
        mut raw: ProjectSettingsRaw,
        overrides: &ConfigOverrides,
        retained_thumbnails: bool,
    ) -> Result<(), SliceError> {
        // Upstream order (`OrcaSlicer.cpp:4168,4226`): the recording
        // override apply runs inside `materialize_with_overrides`, after
        // the clone completes its defaults.
        let materialized = raw.materialize_with_overrides(overrides, |raw| {
            // `set_deserialize` legacy rewriting (`Config.cpp:577-579`),
            // then the wire-shape normalization of `store_bound` today.
            raw.handle_legacy();
            raw.normalize_wire_vector_shapes()
                .map_err(SliceError::InvalidInput)
        })?;
        self.store_bound_project_config(
            raw,
            materialized,
            retained_thumbnails && !overrides.contains_key("thumbnails"),
        )
    }

    fn store_bound_project_config(
        &mut self,
        raw: ProjectSettingsRaw,
        materialized_raw: ProjectSettingsRaw,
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
        raw.normalize_preset_filament_config(self_index_rule)?;
        // The materialized clone predates this normalization in the
        // materialize-with-overrides order; apply the same rule so the
        // typed-build map carries the sized self index and id list.
        let mut materialized_raw = materialized_raw;
        materialized_raw.normalize_preset_filament_config(self_index_rule)?;
        // CLI:3193 copies the preset scalar after JSON-load composite conversion.
        let deserialize = if retained_thumbnails {
            deserialize_config_values
        } else {
            deserialize_refreshed_config
        };
        self.settings = deserialize(materialized_raw.into_object())
            .map_err(|error| {
                SliceError::InvalidInput(format!("refreshed project settings are invalid: {error}"))
            })?
            .resolve();
        self.documents.project_settings_raw = raw;
        Ok(())
    }
}
