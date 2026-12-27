use super::super::{
    PlateMetadata, Point3d, Project, ProjectDocuments, ProjectModel, ProjectObject, Transform3d,
    plate_selection,
};

pub(super) fn model(
    objects: Vec<ProjectObject>,
    plates: Vec<PlateMetadata>,
    names: Vec<String>,
) -> Project {
    use crate::project::{
        filament_sequence::FilamentSequences,
        model_settings::{Metadata, ModelSettings, PlateSettings},
        slice_info::{SliceInfo, SliceInfoHeader},
    };
    Project::new(
        vec![ProjectModel::new(
            String::new(),
            objects.iter().map(ProjectObject::id).collect(),
        )],
        objects,
        plates,
        Default::default(),
        ProjectDocuments {
            model_settings: ModelSettings {
                objects: Vec::new(),
                plates: names
                    .into_iter()
                    .map(|value| PlateSettings {
                        metadata: vec![Metadata {
                            key: "plater_name".into(),
                            value,
                        }],
                        model_instances: Vec::new(),
                    })
                    .collect(),
                assemble: None,
            },
            project_settings_raw: Default::default(),
            source_filename: String::new(),
            embedded_post_process_nonempty: false,
            embedded_process_compatible: true,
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
            config_composer: crate::project::domain::ConfigComposer::CliRun,
            project_presets: Vec::new(),
        },
    )
}

impl Project {
    pub(crate) fn place_fixed_assembly_plates(&mut self, arranged: &[usize]) {
        let (cols, dimensions) = (
            plate_selection::compute_colum_count(self.plates.len()),
            plate_selection::plate_dimensions(&self.settings),
        );
        for (index, plate) in self.plates.iter().enumerate() {
            if arranged.contains(&index) {
                continue;
            }
            let (x, y) = plate_selection::plate_origin_at(index, cols, dimensions);
            for &[id, _, _] in plate.instances() {
                let object = &mut self.objects[id as usize - 1];
                object.instances[0].transform =
                    Transform3d::IDENTITY.pretranslated(Point3d::new(x, y, 0.0));
                object.import_instances.clone_from(&object.instances);
            }
        }
    }
}
