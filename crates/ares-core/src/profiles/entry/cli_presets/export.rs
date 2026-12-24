use super::super::CliPresetProject;
use super::{
    ConfigOverrides, LoadSettingsRequest, LoadedProfileProject, NativeRefreshPresets,
    PresetCatalogHandle, Project, SelectedProfile, SliceError, export_loaded_project_settings,
    export_prepared_settings,
};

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

    /// Save the composed configuration of a BBL 3MF without slicing a plate.
    pub fn export_settings_with_load_settings(
        self,
        request: &LoadSettingsRequest<'_>,
        enable_timelapse: bool,
        overrides: &ConfigOverrides,
    ) -> Result<Vec<u8>, SliceError> {
        self.export_settings_with_load_settings_for_cli(request, enable_timelapse, overrides, true)
    }

    /// Saved project first with later non-3MF inputs: the final positional
    /// input clears `is_bbl_3mf`, so the BBL-only prime-tower and recenter
    /// steps stay off (`OrcaSlicer.cpp:1740,4426`).
    pub fn export_settings_with_load_settings_after_saved(
        self,
        request: &LoadSettingsRequest<'_>,
        enable_timelapse: bool,
        overrides: &ConfigOverrides,
    ) -> Result<Vec<u8>, SliceError> {
        self.export_settings_with_load_settings_for_cli(request, enable_timelapse, overrides, false)
    }

    fn export_settings_with_load_settings_for_cli(
        self,
        request: &LoadSettingsRequest<'_>,
        enable_timelapse: bool,
        overrides: &ConfigOverrides,
        cli_bbl_3mf: bool,
    ) -> Result<Vec<u8>, SliceError> {
        if !self.is_bbl_family_3mf() {
            return Err(SliceError::InvalidInput(
                "expected a BBL-family 3MF".to_owned(),
            ));
        }
        let (input, loaded) = self.into_parts();
        let (composed, names) = {
            let embedded_raw = loaded
                .as_deref()
                .and_then(LoadedProfileProject::embedded_raw);
            crate::profiles::load_settings::compose_project_load_settings(
                (
                    crate::InputFormat::detect(input.as_slice()),
                    input.as_slice(),
                    embedded_raw,
                ),
                request,
                false,
            )?
        };
        let profile = SelectedProfile {
            settings: composed.profile.settings(),
            profile_raw: &composed.raw,
            filament_raws: &composed.filament_raws,
            validate_post_process: false,
            enable_timelapse,
            load_names: Some(&names),
            retained_refresh: None,
            full_fff_config: None,
        };
        let (project, preparation) = if cli_bbl_3mf {
            Project::from_3mf_with_profiles(
                (input.as_slice(), loaded),
                profile,
                overrides,
                (None, &crate::plater::NO_EDITS),
                None,
            )?
        } else {
            let (project, preparation) = match loaded {
                Some(loaded) => loaded.into_profile_project()?,
                None => crate::project::load_project_for_profiles(input.as_slice())?,
            };
            Project::with_3mf_profiles(
                (project, preparation),
                profile,
                overrides,
                (None, &crate::plater::NO_EDITS),
                (None, None, false),
            )?
        };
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
}
