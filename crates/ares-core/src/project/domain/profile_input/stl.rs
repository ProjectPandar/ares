use crate::project::domain::object_id::ObjectIdCounter;

use super::{
    FilamentSequences, ModelSettings, PlateMetadata, Project, ProjectDocuments, ProjectInstance,
    ProjectModel, ProjectObject, SelectedProfile, SliceError,
};

struct ModelPartInstance {
    transform: crate::Transform3d,
    filament_slot: Option<crate::OrcaInt>,
    printable: bool,
    auto_drop: bool,
}

impl Project {
    /// Replaces only the composed profile settings/raw view, keeping the
    /// prepared model objects (used by the slice-time PA pattern regeneration).
    pub(crate) fn apply_selected_profile_settings(
        &mut self,
        profile: SelectedProfile<'_>,
        overrides: &crate::ConfigOverrides,
    ) -> Result<(), SliceError> {
        let (settings, raw, _) = super::stl_settings::compose(profile, overrides)?;
        self.settings = settings;
        self.documents.project_settings_raw = raw;
        Ok(())
    }

    pub(crate) fn with_stl_profiles(
        &self,
        profile: SelectedProfile<'_>,
        overrides: &crate::ConfigOverrides,
    ) -> Result<(Self, crate::options::flush_matrix::PreparationContext), SliceError> {
        let (settings, raw, preparation) = super::stl_settings::compose(profile, overrides)?;
        let mut project = self.copy_stl_model();
        project.settings = settings;
        project.documents.project_settings_raw = raw;
        if project.has_plate_records {
            project = crate::plater::reload_slice_plate_membership(project);
        }
        Ok((project, preparation))
    }

    pub(crate) fn with_settings_raw(
        mut self,
        settings: crate::ProjectSettings,
        raw: crate::project::raw_settings::ProjectSettingsRaw,
    ) -> Self {
        self.settings = settings;
        self.documents.project_settings_raw = raw;
        self
    }

    pub(crate) fn from_stl_with_profiles(
        input: &[u8],
        filename: &str,
        profile: SelectedProfile<'_>,
        overrides: &crate::ConfigOverrides,
    ) -> Result<(Self, crate::options::flush_matrix::PreparationContext), SliceError> {
        let (settings, raw, preparation) = super::stl_settings::compose(profile, overrides)?;
        let imported = crate::ImportedStl::read(input, filename).map_err(SliceError::model_read)?;
        Ok((
            Self::from_imported_stl(imported, settings, raw),
            preparation,
        ))
    }

    /// DRC model bytes with the selected profiles (`Format/DRC.cpp:104-121`,
    /// `Model.cpp:462-463`): the DRC reader already flips negative volumes and
    /// centers the volume like `ModelObject::add_volume`.
    pub(crate) fn from_drc_with_profiles(
        input: &[u8],
        filename: &str,
        profile: SelectedProfile<'_>,
        overrides: &crate::ConfigOverrides,
    ) -> Result<(Self, crate::options::flush_matrix::PreparationContext), SliceError> {
        let (settings, raw, preparation) = super::stl_settings::compose(profile, overrides)?;
        let volume = crate::project::drc::read(input, filename).map_err(SliceError::model_read)?;
        let transform = volume.on_bed_transform();
        Ok((
            Self::from_model_part(
                volume,
                ModelPartInstance {
                    transform,
                    filament_slot: None,
                    printable: true,
                    auto_drop: true,
                },
                settings,
                raw,
            ),
            preparation,
        ))
    }

    pub(crate) fn from_imported_stl_with_profiles(
        imported: &crate::ImportedStl,
        profile: SelectedProfile<'_>,
        overrides: &crate::ConfigOverrides,
    ) -> Result<(Self, crate::options::flush_matrix::PreparationContext), SliceError> {
        let (settings, raw, preparation) = super::stl_settings::compose(profile, overrides)?;
        Ok((
            Self::from_imported_stl(imported.clone(), settings, raw),
            preparation,
        ))
    }

    pub(crate) fn from_imported_stl(
        imported: crate::ImportedStl,
        settings: crate::ProjectSettings,
        raw: crate::project::raw_settings::ProjectSettingsRaw,
    ) -> Self {
        let transform = imported.ground_transform();
        let source_offset = imported.cli_source_offset();
        let repair_id_offset = imported.cli_repair_id_offset();
        let mut volume = imported.volume;
        if let Some(offset) = source_offset {
            volume.source_provenance.offset = offset.map(|value| Some(f64::from(value)));
        }
        let mut project = Self::from_model_part(
            volume,
            ModelPartInstance {
                transform,
                filament_slot: imported.cli_filament_slot,
                printable: imported.instance_printable,
                auto_drop: imported.instance_auto_drop,
            },
            settings,
            raw,
        );
        project.cli_repair_id_offset = repair_id_offset;
        project
    }

    pub(crate) fn from_obj_with_profiles(
        volume: &crate::ProjectVolume,
        profile: SelectedProfile<'_>,
        overrides: &crate::ConfigOverrides,
    ) -> Result<(Self, crate::options::flush_matrix::PreparationContext), SliceError> {
        let (settings, raw, preparation) = super::stl_settings::compose(profile, overrides)?;
        Ok((
            Self::from_model_part(
                volume.clone(),
                ModelPartInstance {
                    transform: volume.on_bed_transform(),
                    filament_slot: None,
                    printable: true,
                    auto_drop: true,
                },
                settings,
                raw,
            ),
            preparation,
        ))
    }

    fn from_model_part(
        volume: crate::ProjectVolume,
        placement: ModelPartInstance,
        settings: crate::ProjectSettings,
        raw: crate::project::raw_settings::ProjectSettingsRaw,
    ) -> Self {
        let embedded_process_compatible =
            crate::project_slice::compatibility::reject_incompatible_process(&raw).is_ok();
        let filename = volume.source_model_path().to_owned();
        // Model.cpp:501–508,631–645 creates a fresh mesh volume before its default instance.
        let mut object_ids = ObjectIdCounter::model_read();
        object_ids.add_object();
        object_ids.add_volume();
        let label_id = object_ids.add_instance();
        let instance = ProjectInstance::new(
            [1, 0, label_id],
            placement.printable,
            placement.auto_drop,
            placement.transform,
        );
        let object = ProjectObject::new(
            filename.to_owned(),
            1,
            (
                filename.to_owned(),
                String::new(),
                Default::default(),
                crate::RegionOptionOverrides {
                    extruder: placement.filament_slot,
                    ..Default::default()
                },
            ),
            vec![volume],
            vec![instance],
        );
        let mut project = Self::new(
            vec![ProjectModel::new(filename, vec![1])],
            vec![object],
            vec![PlateMetadata::new(1, vec![[1, 0, label_id]])],
            settings,
            ProjectDocuments {
                model_settings: ModelSettings {
                    objects: Vec::new(),
                    plates: Vec::new(),
                    assemble: None,
                },
                project_settings_raw: raw,
                embedded_post_process_nonempty: false,
                embedded_process_compatible,
                config_substitutions: Vec::new(),
                filament_sequences: FilamentSequences(Default::default()),
                has_painted_layer_height_profile: false,
                bbl_family_3mf: false,
                cli_bbl_3mf: false,
                preset_file_version: None,
                model_metadata: Default::default(),
                preset_selection: None,
                config_composer: crate::project::domain::ConfigComposer::CliRun,
                project_presets: Vec::new(),
            },
        );
        if let Some(slot) = placement.filament_slot.filter(|slot| slot.0 > 0) {
            project.cli_used_filaments.insert(slot.0);
        }
        project.cli_loaded_object_id = ObjectIdCounter::cli_loaded(1, project.objects(), 0, None);
        project
    }
}
