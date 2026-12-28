//! `Project` construction for STEP CAD imports (1 `ProjectObject` with
//! N `ProjectVolume`s preserving relative offsets, `STEP.cpp:564-685`).

use super::{
    PlateMetadata, Point3d, Project, ProjectDocuments, ProjectInstance, ProjectModel,
    ProjectObject, ProjectVolume, SelectedProfile, Transform3d, object_id::ObjectIdCounter,
};
use crate::{
    ConfigOverrides, SliceError, SliceOptions,
    cad::{self, CadImportOptions, NamedMesh},
    options::flush_matrix::PreparationContext,
    project::{
        filament_sequence::FilamentSequences,
        model_settings::ModelSettings,
        raw_settings::ProjectSettingsRaw,
        slice_info::{SliceInfo, SliceInfoHeader},
    },
};

impl ProjectVolume {
    pub(crate) fn set_transform_and_preparation(&mut self, transform: Transform3d) {
        self.transform = transform;
        self.set_mesh_preparation(Point3d::new(0.0, 0.0, 0.0), transform, self.id as i32);
    }
}

impl Project {
    pub(crate) fn from_cad_volumes(
        filename: &str,
        volumes: Vec<ProjectVolume>,
        ground_z: f64,
        settings: crate::ProjectSettings,
        raw: ProjectSettingsRaw,
    ) -> Self {
        let embedded_process_compatible =
            crate::project_slice::compatibility::reject_incompatible_process(&raw).is_ok();
        let mut object_ids = ObjectIdCounter::model_read();
        object_ids.add_object();
        for _ in &volumes {
            object_ids.add_volume();
        }
        let label_id = object_ids.add_instance();
        let transform = Transform3d::IDENTITY.pretranslated(Point3d::new(0.0, 0.0, ground_z));
        let instance = ProjectInstance::new([1, 0, label_id], true, true, transform);
        let mut object = ProjectObject::new(
            filename.to_owned(),
            1,
            (
                filename.to_owned(),
                String::new(),
                Default::default(),
                Default::default(),
            ),
            volumes,
            vec![instance],
        );
        object.input_file = filename.to_owned();
        let mut project = Self::new(
            vec![ProjectModel::new(filename.to_owned(), vec![1])],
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
                slice_info: SliceInfo {
                    header: SliceInfoHeader { items: Vec::new() },
                },
                filament_sequences: FilamentSequences(Default::default()),
                plate_documents: Vec::new(),
                has_painted_layer_height_profile: false,
                bbl_family_3mf: false,
                cli_bbl_3mf: false,
                preset_file_version: None,
                model_metadata: Default::default(),
                preset_selection: None,
                config_composer: super::ConfigComposer::CliRun,
                project_presets: Vec::new(),
            },
        );
        project.cli_loaded_object_id = ObjectIdCounter::cli_loaded(1, project.objects(), 0, None);
        project
    }

    pub(crate) fn from_cad_with_default_settings(
        filename: &str,
        volumes: Vec<ProjectVolume>,
        ground_z: f64,
    ) -> Result<Self, SliceError> {
        let (project, _) = Self::from_cad_with_slice_options(
            filename,
            volumes,
            ground_z,
            &SliceOptions::default(),
            &ConfigOverrides::default(),
        )?;
        Ok(project)
    }

    pub(crate) fn from_cad_with_slice_options(
        filename: &str,
        volumes: Vec<ProjectVolume>,
        ground_z: f64,
        options: &SliceOptions,
        overrides: &ConfigOverrides,
    ) -> Result<(Self, PreparationContext), SliceError> {
        let (settings, raw, preparation) =
            crate::project_slice::option_stl::default_settings_with_overrides(options, overrides)?;
        let mut project = Self::from_cad_volumes(filename, volumes, ground_z, settings, raw);
        let center = crate::project_slice::option_stl::bed_center_of(&project);
        project.center_instances_around_point(center);
        project.drop_instances_to_ground();
        Ok((project, preparation))
    }

    pub(crate) fn from_cad_meshes_with_profiles(
        filename: &str,
        meshes: Vec<NamedMesh>,
        profile: SelectedProfile<'_>,
        overrides: &ConfigOverrides,
    ) -> Result<(Self, PreparationContext), SliceError> {
        let (settings, raw, preparation) =
            super::profile_input::compose_stl_settings(profile, overrides)?;
        let (volumes, ground_z) = cad::build_cad_volumes(filename, meshes)?;
        Ok((
            Self::from_cad_volumes(filename, volumes, ground_z, settings, raw),
            preparation,
        ))
    }

    pub(crate) fn from_step_with_profiles(
        input: &[u8],
        filename: &str,
        options: CadImportOptions,
        profile: SelectedProfile<'_>,
        overrides: &ConfigOverrides,
    ) -> Result<(Self, PreparationContext), SliceError> {
        let meshes = crate::step::load_step_meshes(input, options)?;
        Self::from_cad_meshes_with_profiles(filename, meshes, profile, overrides)
    }
}
