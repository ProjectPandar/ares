use crate::project::domain::object_id::ObjectIdCounter;

use super::{
    FilamentSequences, ModelSettings, PlateMetadata, Project, ProjectDocuments, ProjectInstance,
    ProjectModel, ProjectObject, SelectedProfile, SliceError, SliceInfo, SliceInfoHeader,
};

impl Project {
    pub(crate) fn with_stl_profiles(
        &self,
        profile: SelectedProfile<'_>,
        overrides: &crate::ConfigOverrides,
    ) -> Result<(Self, crate::options::flush_matrix::PreparationContext), SliceError> {
        let (settings, raw, preparation) = super::stl_settings::compose(profile, overrides)?;
        let mut project = self.copy_stl_model();
        project.settings = settings;
        project.documents.project_settings_raw = raw;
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
        let imported = crate::ImportedStl::read(input, filename)
            .map_err(|error| SliceError::StlModelRead(Box::new(error)))?;
        Ok((
            Self::from_imported_stl(imported, settings, raw),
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
        let volume = imported.volume;
        let filename = volume.source_model_path().to_owned();
        // STL.cpp creates the volume before the default instance, unlike 3MF build import.
        let mut object_ids = ObjectIdCounter::model_read();
        object_ids.add_object();
        object_ids.add_volume();
        let label_id = object_ids.add_instance();
        let instance = ProjectInstance::new([1, 0, label_id], true, true, transform);
        let object = ProjectObject::new(
            filename.to_owned(),
            1,
            (
                filename.to_owned(),
                String::new(),
                Default::default(),
                crate::RegionOptionOverrides {
                    extruder: imported.cli_filament_slot,
                    ..Default::default()
                },
            ),
            vec![volume],
            vec![instance],
        );
        Self::new(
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
                config_substitutions: Vec::new(),
                slice_info: SliceInfo {
                    header: SliceInfoHeader { items: Vec::new() },
                },
                filament_sequences: FilamentSequences(Default::default()),
                plate_documents: Vec::new(),
                has_painted_layer_height_profile: false,
                bbl_family_3mf: false,
                preset_file_version: None,
                model_metadata: Default::default(),
                preset_selection: None,
                config_composer: crate::project::domain::ConfigComposer::CliRun,
            },
        )
    }
}
