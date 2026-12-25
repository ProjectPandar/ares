use super::super::CliPresetProject;
use super::{
    ConfigOverrides, LoadSettingsRequest, LoadedProfileProject, NativeRefreshPresets,
    PresetCatalogHandle, Project, SelectedProfile, SliceError, export_loaded_project_settings,
    export_prepared_settings,
};
use crate::options::flush_matrix::PreparationContext;

impl CliPresetProject {
    /// Compose the already-loaded project with the installed system presets
    /// before an export that does not replace presets (`OrcaSlicer.cpp:3197-3200`).
    pub fn into_refreshed_project(
        self,
        request: &LoadSettingsRequest<'_>,
        refresh: Option<&NativeRefreshPresets>,
        catalog: Option<&PresetCatalogHandle>,
    ) -> Result<Project, SliceError> {
        let loaded = self
            .loaded
            .ok_or_else(|| SliceError::InvalidInput("expected a saved 3MF".to_owned()))?;
        let retained =
            refresh.map(|presets| crate::profiles::ProjectPresetRefresh::native(presets, false));
        crate::profiles::project_for_3mf_export(
            (self.input.as_slice(), request, &ConfigOverrides::default()),
            loaded,
            retained,
            catalog,
        )
        .map(|(project, _)| project)
    }

    /// Export saved project settings using the already-loaded 3MF and an
    /// installation preset catalog, without reopening the archive.
    pub fn export_settings_with_catalog(
        self,
        catalog: &PresetCatalogHandle,
        overrides: &ConfigOverrides,
    ) -> Result<Vec<u8>, SliceError> {
        let Some(loaded) = self.loaded else {
            return crate::project::export_project_settings_with_catalog(
                self.input.as_slice(),
                catalog,
            );
        };
        let (project, preparation) = if loaded.is_bbl_family_3mf() {
            loaded.into_direct_project(overrides)?
        } else {
            loaded.into_unretained_project(overrides)?
        };
        export_loaded_project_settings(project, preparation, Some(catalog))
    }

    /// Refresh and validate the loaded project with the saved-export refresh inputs.
    pub fn validate_project_with_refresh(
        self,
        (request, overrides): (&LoadSettingsRequest<'_>, &ConfigOverrides),
        refresh: Option<&NativeRefreshPresets>,
        catalog: Option<&PresetCatalogHandle>,
        (uptodate, skip_modified_gcodes): (bool, bool),
    ) -> Result<Project, SliceError> {
        let Self { input, loaded, .. } = self;
        let loaded =
            loaded.ok_or_else(|| SliceError::InvalidInput("expected a saved 3MF".to_owned()))?;
        let retained = refresh.map(|presets| {
            crate::profiles::ProjectPresetRefresh::native(presets, skip_modified_gcodes)
                .with_cli_uptodate(uptodate)
        });
        let (project, _) = crate::profiles::project_for_3mf_export(
            (input.as_slice(), request, overrides),
            loaded,
            retained,
            catalog,
        )?;
        project
            .settings()
            .validate_loaded_config(&project.documents().project_settings_raw, true)?;
        Ok(project)
    }

    /// Refresh the original project with the same dirty columns as a 3MF export.
    pub fn export_settings_with_refresh(
        self,
        (request, overrides): (&LoadSettingsRequest<'_>, &ConfigOverrides),
        refresh: Option<&NativeRefreshPresets>,
        catalog: Option<&PresetCatalogHandle>,
        (uptodate, skip_modified_gcodes): (bool, bool),
    ) -> Result<Vec<u8>, SliceError> {
        let Self { input, loaded, .. } = self;
        let loaded =
            loaded.ok_or_else(|| SliceError::InvalidInput("expected a saved 3MF".to_owned()))?;
        // OrcaSlicer.cpp:3512 refreshes a project without settings, too.
        let no_presets = NativeRefreshPresets::default();
        let refresh = refresh.or((uptodate && loaded.is_bbl_family_3mf()).then_some(&no_presets));
        let retained = refresh.map(|presets| {
            crate::profiles::ProjectPresetRefresh::native(presets, skip_modified_gcodes)
                .with_cli_uptodate(uptodate)
        });
        let (project, preparation) = crate::profiles::project_for_3mf_export(
            (input.as_slice(), request, overrides),
            loaded,
            retained,
            catalog,
        )?;
        export_prepared_settings(
            &project,
            project.documents().project_settings_raw.clone(),
            &preparation,
            overrides,
            project.cli_filament_count(),
        )
    }

    /// Recompose and validate a loaded 3MF with the CLI preset request.
    pub fn validate_project_with_load_settings(
        self,
        request: &LoadSettingsRequest<'_>,
        enable_timelapse: bool,
        overrides: &ConfigOverrides,
    ) -> Result<Project, SliceError> {
        let (project, _) = self.project_and_preparation_with_load_settings(
            request,
            enable_timelapse,
            overrides,
            (None, false, false),
        )?;
        project
            .settings()
            .validate_loaded_config(&project.documents().project_settings_raw, true)?;
        Ok(project)
    }

    fn project_and_preparation_with_load_settings(
        self,
        request: &LoadSettingsRequest<'_>,
        enable_timelapse: bool,
        overrides: &ConfigOverrides,
        (refresh, uptodate, skip_modified_gcodes): (Option<&NativeRefreshPresets>, bool, bool),
    ) -> Result<(Project, PreparationContext), SliceError> {
        let (input, loaded) = self.into_parts();
        let (composed, names) = {
            let embedded_raw = loaded
                .as_deref()
                .and_then(LoadedProfileProject::embedded_raw);
            crate::profiles::load_settings::compose_project_load_settings(
                (input.as_slice(), embedded_raw),
                request,
                false,
            )?
        };
        let retained_refresh = refresh.map(|presets| {
            crate::profiles::ProjectPresetRefresh::native(presets, skip_modified_gcodes)
                .with_cli_uptodate(uptodate)
        });
        let profile = SelectedProfile {
            settings: composed.profile.settings(),
            profile_raw: &composed.raw,
            filament_raws: &composed.filament_raws,
            validate_post_process: false,
            enable_timelapse,
            load_names: Some(&names),
            retained_refresh,
            full_fff_config: None,
        };
        Project::from_3mf_with_profiles(
            (input.as_slice(), loaded),
            profile,
            overrides,
            (None, &crate::plater::NO_EDITS),
            None,
        )
    }

    /// Save the composed configuration of a BBL 3MF without slicing a plate.
    pub fn export_settings_with_load_settings(
        self,
        request: &LoadSettingsRequest<'_>,
        enable_timelapse: bool,
        overrides: &ConfigOverrides,
        retained: (Option<&NativeRefreshPresets>, bool, bool),
    ) -> Result<Vec<u8>, SliceError> {
        let (project, preparation) = self.project_and_preparation_with_load_settings(
            request,
            enable_timelapse,
            overrides,
            retained,
        )?;
        // Config.cpp's preset deserializer binds vector-valued preset tokens
        // as vectors before ConfigBase::save_to_json calls vserialize().
        let mut raw = project.documents().project_settings_raw.clone();
        raw.normalize_wire_vector_shapes()
            .map_err(SliceError::InvalidInput)?;
        export_prepared_settings(
            &project,
            raw,
            &preparation,
            overrides,
            project.cli_filament_count(),
        )
    }

    /// `OrcaSlicer.cpp:3466-3481`: validate machine-switch variant changes on
    /// saved-project `--info` invocations that pass `--load-settings`.
    pub fn validate_saved_load_settings(
        &self,
        request: &LoadSettingsRequest<'_>,
    ) -> Result<(), SliceError> {
        if request.settings.is_empty() && request.filaments.is_empty() {
            return Ok(());
        }
        let Some(loaded) = self.loaded.as_deref().filter(|l| l.is_bbl_family_3mf()) else {
            return Ok(());
        };
        let Some(embedded_raw) = loaded.embedded_raw() else {
            return Ok(());
        };
        let (composed, names) = crate::profiles::load_settings::compose_project_load_settings(
            (self.input.as_slice(), Some(embedded_raw)),
            request,
            false,
        )?;
        crate::project::validate_saved_machine_switch(
            embedded_raw,
            composed.profile.settings(),
            &composed.raw,
            &names,
        )
    }
}
