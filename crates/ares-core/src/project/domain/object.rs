use super::{PaintChannel, Project, ProjectInstance, ProjectVolume};
use crate::{
    ObjectOptionOverrides, RegionOptionOverrides, project::layer_config_ranges::LayerConfigRange,
};

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectModel {
    pub(super) path: String,
    pub(super) object_ids: Vec<u32>,
}

impl ProjectModel {
    pub(in crate::project) fn insert_object_after(&mut self, source: u32, id: u32) {
        if let Some(index) = self.object_ids.iter().position(|&object| object == source) {
            self.object_ids.insert(index + 1, id);
        }
    }

    pub(crate) fn new(path: String, object_ids: Vec<u32>) -> Self {
        Self { path, object_ids }
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn object_ids(&self) -> &[u32] {
        &self.object_ids
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectObject {
    pub(super) source_model_path: String,
    /// Split files this object's components referenced while loading.
    pub(in crate::project) component_model_files: std::collections::BTreeSet<String>,
    pub(super) id: u32,
    pub(in crate::project) backup_id: Option<i32>,
    pub(in crate::project) cut_identity: Option<crate::project::cut_information::CutIdentity>,
    pub(in crate::project) multi_groove: bool,
    pub(super) name: String,
    pub(super) module: String,
    pub(super) object_overrides: ObjectOptionOverrides,
    pub(super) region_overrides: RegionOptionOverrides,
    pub(super) layer_config_ranges: Vec<LayerConfigRange>,
    pub(super) layer_height_profile: Vec<f64>,
    pub(super) volumes: Vec<ProjectVolume>,
    pub(super) instances: Vec<ProjectInstance>,
    pub(super) import_instances: Vec<ProjectInstance>,
    pub(in crate::project) brim_points: Vec<crate::project::brim_ear_points::BrimPoint>,
    /// The ModelConfig keys the plater set (`Some`) or erased (`None`) since the load.
    pub(crate) config_edits: std::collections::BTreeMap<String, Option<String>>,
    /// Set on the copies of the other-vendor instance split
    /// (`bbs_3mf.cpp:2173`): the object IDs the importer spent on discarded
    /// instances while it built the copy.
    pub(in crate::project) split_allocation: Option<u32>,
    /// `ModelObject::origin_translation` accumulated by the non-3MF window load.
    pub(in crate::project) origin_translation: crate::Point3d,
}

impl Project {
    pub(crate) fn set_object_name(&mut self, object: usize, name: String) {
        self.objects[object].name = name;
    }
}

impl ProjectObject {
    pub(crate) fn new(
        source_model_path: String,
        id: u32,
        metadata: (String, String, ObjectOptionOverrides, RegionOptionOverrides),
        volumes: Vec<ProjectVolume>,
        instances: Vec<ProjectInstance>,
    ) -> Self {
        Self {
            source_model_path,
            component_model_files: Default::default(),
            id,
            backup_id: None,
            cut_identity: None,
            multi_groove: false,
            name: metadata.0,
            module: metadata.1,
            object_overrides: metadata.2,
            region_overrides: metadata.3,
            layer_config_ranges: Vec::new(),
            layer_height_profile: Vec::new(),
            volumes,
            import_instances: instances.clone(),
            instances,
            brim_points: Vec::new(),
            config_edits: Default::default(),
            split_allocation: None,
            origin_translation: crate::Point3d::new(0.0, 0.0, 0.0),
        }
    }

    pub(crate) fn add_instance(&mut self, instance: ProjectInstance) {
        self.instances.push(instance.clone());
        self.import_instances.push(instance);
    }

    pub(crate) fn clone_without_instances(&self) -> Self {
        let mut clone = self.clone();
        clone.instances.clear();
        clone.import_instances.clear();
        // Model.cpp:649-655 (Model::add_object(const ModelObject&)).
        if clone
            .region_overrides
            .extruder
            .as_ref()
            .is_none_or(|extruder| extruder.0 == 0)
        {
            clone.region_overrides.extruder = Some(crate::OrcaInt(1));
        }
        clone
    }

    /// bbs_3mf.cpp:2362-2376: a model-part volume without source provenance
    /// gets the loaded archive filename and its one-based object/volume ordinals.
    pub(crate) fn seed_missing_model_part_source(&mut self, filename: &str, object_index: usize) {
        if filename.is_empty() {
            return;
        }
        for (volume_index, volume) in self.volumes.iter_mut().enumerate() {
            if volume.volume_type() != super::ProjectVolumeType::ModelPart
                || !volume.source_provenance.input_file.is_empty()
            {
                continue;
            }
            volume.source_provenance.input_file = filename.to_owned();
            if volume.source_provenance.object_index < 0 {
                volume.source_provenance.object_index = object_index as i32;
            }
            if volume.source_provenance.volume_index < 0 {
                volume.source_provenance.volume_index = volume_index as i32;
            }
        }
    }

    pub fn id(&self) -> u32 {
        self.id
    }

    pub fn source_model_path(&self) -> &str {
        &self.source_model_path
    }

    pub(crate) fn component_model_files(&self) -> &std::collections::BTreeSet<String> {
        &self.component_model_files
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// `ModelObject::is_cut()` (`Model.hpp:580` at v2.5.5): valid cut information is attached.
    pub fn is_cut(&self) -> bool {
        self.cut_identity.is_some()
    }

    pub fn module(&self) -> &str {
        &self.module
    }

    /// Any model part carries paint on `channel` (`ModelObject::is_*_painted`).
    pub fn is_painted(&self, channel: PaintChannel) -> bool {
        self.volumes.iter().any(|volume| volume.is_painted(channel))
    }

    /// PrintApply.cpp:998 and PrintObjectSlice.cpp:1208–1210.
    pub(crate) fn is_mm_painted(&self, logical_filament_count: usize) -> bool {
        logical_filament_count > 1 && self.is_painted(PaintChannel::Color)
    }

    pub(crate) fn is_fuzzy_skin_painted(&self) -> bool {
        self.is_painted(PaintChannel::Fuzzy)
    }

    pub fn object_overrides(&self) -> &ObjectOptionOverrides {
        &self.object_overrides
    }

    pub fn region_overrides(&self) -> &RegionOptionOverrides {
        &self.region_overrides
    }

    pub fn layer_config_ranges(&self) -> &[LayerConfigRange] {
        &self.layer_config_ranges
    }

    pub(crate) fn set_layer_config_ranges(&mut self, ranges: Vec<LayerConfigRange>) {
        self.layer_config_ranges = ranges;
    }

    pub(in crate::project) fn set_cut_connector(
        &mut self,
        volume: usize,
        connector: crate::project::cut_information::CutConnector,
    ) {
        self.volumes[volume].cut_connector = Some(connector);
    }

    pub fn volumes(&self) -> &[ProjectVolume] {
        &self.volumes
    }

    pub fn instances(&self) -> &[ProjectInstance] {
        &self.instances
    }

    pub(crate) fn is_split_copy(&self) -> bool {
        self.split_allocation.is_some()
    }
}
