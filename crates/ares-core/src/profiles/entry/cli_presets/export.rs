use super::super::CliPresetProject;
use super::{
    ConfigOverrides, GenerationMetadata, LoadSettingsRequest, LoadSettingsSliceRequest,
    LoadedProfileProject, NativeRefreshPresets, PresetCatalogHandle, ProcessedGCode, Project,
    SelectedProfile, SliceError, SlicerContext, export_loaded_project_settings,
    export_prepared_settings, load_settings,
};
use crate::options::flush_matrix::PreparationContext;

type SettingsExport = (Vec<u8>, Vec<crate::SavedProjectDiagnostic>);

impl CliPresetProject {
    /// Compose the already-loaded project with the installed system presets
    /// before an export that does not replace presets (`OrcaSlicer.cpp:3197-3200`).
    pub fn into_refreshed_project(
        self,
        request: &LoadSettingsRequest<'_>,
        refresh: Option<&NativeRefreshPresets>,
        catalog: Option<&PresetCatalogHandle>,
        options: (bool, bool),
    ) -> Result<Project, SliceError> {
        self.into_refreshed_project_with_plate(
            request,
            refresh,
            catalog,
            (options.0, options.1, None),
        )
    }

    pub fn into_refreshed_project_with_plate(
        self,
        request: &LoadSettingsRequest<'_>,
        refresh: Option<&NativeRefreshPresets>,
        catalog: Option<&PresetCatalogHandle>,
        (uptodate, enable_timelapse, plate): (bool, bool, Option<u32>),
    ) -> Result<Project, SliceError> {
        let mut loaded = self
            .loaded
            .ok_or_else(|| SliceError::InvalidInput("expected a saved 3MF".to_owned()))?;
        if uptodate && !loaded.is_bbl_family_3mf() {
            loaded.apply_unmarked_uptodate_fields(
                request.settings.is_empty(),
                request.filaments.is_empty(),
            )?;
        }
        let retained = refresh.map(|presets| {
            crate::profiles::ProjectPresetRefresh::native(presets, false)
                .with_cli_uptodate(uptodate)
        });
        let (project, _) = crate::profiles::project_for_3mf_export_with_plate(
            (self.input.as_slice(), request, request.overrides),
            loaded,
            retained,
            (catalog, uptodate, enable_timelapse),
            plate,
        )?;
        project
            .settings()
            .validate_loaded_config(&project.documents().project_settings_raw, true)?;
        Ok(project)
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
        export_loaded_project_settings(project, preparation, Some(catalog), self.arrange)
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
            (catalog, uptodate, false),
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
    ) -> Result<SettingsExport, SliceError> {
        let Self {
            input,
            loaded,
            arrange,
        } = self;
        let loaded =
            loaded.ok_or_else(|| SliceError::InvalidInput("expected a saved 3MF".to_owned()))?;
        // OrcaSlicer.cpp:3512 refreshes a project without settings, too.
        let no_presets = NativeRefreshPresets::default();
        let refresh = refresh.or(
            (uptodate && catalog.is_none() && loaded.is_bbl_family_3mf()).then_some(&no_presets),
        );
        let retained = refresh.map(|presets| {
            crate::profiles::ProjectPresetRefresh::native(presets, skip_modified_gcodes)
                .with_cli_uptodate(uptodate)
        });
        let (mut project, preparation) = crate::profiles::project_for_3mf_export(
            (input.as_slice(), request, overrides),
            loaded,
            retained,
            (catalog, uptodate, false),
        )?;
        let mut raw = project.documents().project_settings_raw.clone();
        if let Some(arrange) = arrange {
            arrange.store_towers(project.clone(), &mut raw, (&preparation, overrides))?;
        }
        let json = export_prepared_settings(
            &project,
            raw,
            &preparation,
            overrides,
            project.cli_filament_count(),
        )?;
        let events = project.take_saved_project_load_events();
        Ok((json, events))
    }

    /// Recompose and validate a loaded 3MF with the CLI preset request.
    pub fn validate_project_with_load_settings(
        self,
        request: &LoadSettingsRequest<'_>,
        enable_timelapse: bool,
        overrides: &ConfigOverrides,
    ) -> Result<Project, SliceError> {
        let (project, _, _) = self.project_and_preparation_with_load_settings(
            (request, overrides),
            enable_timelapse,
            (None, None),
            (false, false),
        )?;
        project
            .settings()
            .validate_loaded_config(&project.documents().project_settings_raw, true)?;
        Ok(project)
    }

    fn project_and_preparation_with_load_settings(
        self,
        (request, overrides): (&LoadSettingsRequest<'_>, &ConfigOverrides),
        enable_timelapse: bool,
        (refresh, catalog): (Option<&NativeRefreshPresets>, Option<&PresetCatalogHandle>),
        (uptodate, skip_modified_gcodes): (bool, bool),
    ) -> Result<(Project, PreparationContext, Option<crate::SettingsArrange>), SliceError> {
        let Self {
            input,
            loaded,
            arrange,
        } = self;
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
        let retained_refresh = match refresh {
            Some(presets) => Some(
                crate::profiles::ProjectPresetRefresh::native(presets, skip_modified_gcodes)
                    .with_cli_uptodate(uptodate),
            ),
            None => catalog
                .filter(|_| {
                    loaded
                        .as_deref()
                        .is_some_and(LoadedProfileProject::is_bbl_family_3mf)
                })
                .map(|catalog| {
                    let cli_bbl_3mf = loaded
                        .as_deref()
                        .is_some_and(|loaded| loaded.project().documents().cli_bbl_3mf);
                    crate::profiles::ProjectPresetRefresh::saved_catalog(catalog, cli_bbl_3mf)
                        .with_cli_uptodate(uptodate)
                }),
        };
        let profile = SelectedProfile {
            settings: composed.profile.settings(),
            profile_raw: &composed.raw,
            filament_raws: &composed.filament_raws,
            validate_post_process: false,
            enable_timelapse,
            load_names: Some(&names),
            retained_refresh,
            full_fff_config: None,
            default_bed_type: names.machine_default_bed_type,
            process_sets_bed_type: composed.profile.process_sets_bed_type(),
        };
        let (project, preparation) = Project::from_3mf_with_profiles(
            (input.as_slice(), "", loaded),
            profile,
            overrides,
            (None, &crate::plater::NO_EDITS),
            None,
        )?;
        Ok((project, preparation, arrange))
    }

    /// Save the composed configuration of a BBL 3MF without slicing a plate.
    pub fn export_settings_with_load_settings(
        self,
        (request, overrides): (&LoadSettingsRequest<'_>, &ConfigOverrides),
        enable_timelapse: bool,
        retained: (Option<&NativeRefreshPresets>, Option<&PresetCatalogHandle>),
        flags: (bool, bool),
    ) -> Result<SettingsExport, SliceError> {
        let (mut project, preparation, arrange) = self.project_and_preparation_with_load_settings(
            (request, overrides),
            enable_timelapse,
            retained,
            flags,
        )?;
        // Config.cpp's preset deserializer binds vector-valued preset tokens
        // as vectors before ConfigBase::save_to_json calls vserialize().
        let mut raw = project.documents().project_settings_raw.clone();
        raw.normalize_wire_vector_shapes()
            .map_err(SliceError::InvalidInput)?;
        if let Some(arrange) = arrange {
            arrange.store_towers(project.clone(), &mut raw, (&preparation, overrides))?;
        }
        let json = export_prepared_settings(
            &project,
            raw,
            &preparation,
            overrides,
            project.cli_filament_count(),
        )?;
        let events = project.take_saved_project_load_events();
        Ok((json, events))
    }

    /// Capture the placed model and the same print as the loose G-code
    /// for OrcaSlicer.cpp:7182–7193,7340–7345.
    pub fn slice_plain_3mf_for_export(
        self,
        request: LoadSettingsSliceRequest<'_>,
        context: SlicerContext<'_>,
    ) -> Result<ProcessedGCode, SliceError> {
        use crate::project_slice::{
            ArchiveSource, ProjectInput, ProjectSource, slice_source_with_archive,
        };
        let (input_bytes, loaded) = self.into_parts();
        let bytes = input_bytes.as_slice();
        let input = ProjectInput::ReplacementCliBytes {
            bytes,
            arrange: context.cli_arrange,
            allow_rotations: context.cli_arrange_rotations,
            allow_multicolor_oneplate: context.cli_allow_multicolor_oneplate,
            align_to_y_axis: context.cli_align_to_y_axis,
            plain_load: true,
            ensure_on_bed: context.cli_ensure_on_bed,
            skip_objects: context.cli_skip_objects,
            repetitions: context.cli_repetitions,
        };
        let is_bbl = loaded
            .as_deref()
            .is_some_and(LoadedProfileProject::is_bbl_family_3mf);
        let arranged = match context.cli_arrange {
            crate::CliArrangeMode::Disable => false,
            crate::CliArrangeMode::Force => true,
            crate::CliArrangeMode::Auto => !is_bbl,
        };
        let mut processed = load_settings::with_load_settings_source(
            (input, bytes, None),
            request,
            None,
            false,
            |source| {
                slice_source_with_archive(
                    ProjectSource {
                        loaded,
                        transforms: context.cli_saved_transforms().to_vec(),
                        ..source
                    },
                    GenerationMetadata::default(),
                    false,
                    context,
                    Some(ArchiveSource::PlainThreeMf),
                )
            },
        )?;
        if !arranged && let Some(archive) = processed.archive.as_mut() {
            archive.plate_instances.clear();
        }
        Ok(processed)
    }

    /// `OrcaSlicer.cpp:2988-3003`: the saved printer must be on the saved
    /// process's printer list.
    pub fn check_saved_process(&self) -> Result<(), SliceError> {
        if self.is_bbl_family_3mf()
            && self
                .project()
                .is_some_and(|project| !project.documents().embedded_process_compatible)
        {
            return Err(SliceError::ProcessNotCompatible);
        }
        Ok(())
    }
}
