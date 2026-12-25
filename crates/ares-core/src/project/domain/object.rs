use super::{Project, ProjectInstance, ProjectVolume};
use crate::{
    ObjectOptionOverrides, RegionOptionOverrides, project::layer_config_ranges::LayerConfigRange,
};

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectModel {
    pub(super) path: String,
    pub(super) object_ids: Vec<u32>,
}

impl ProjectModel {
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

impl super::Project {
    /// `ModelObject::invalidate_cut` (`Model.cpp:2102-2107`) of every object of the cut.
    pub(crate) fn invalidate_cut(&mut self, cut: crate::project::CutIdentity) {
        let objects = self.objects.iter_mut();
        for object in objects.filter(|object| object.cut_identity == Some(cut)) {
            object.cut_identity = None;
            for volume in &mut object.volumes {
                volume.cut_connector = None;
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectObject {
    pub(super) source_model_path: String,
    /// `ModelObject::input_file` (`Model.hpp:387`): the file the object was read from, a 3MF by
    /// `ProjectArchive::input_file` and others by name; empty after a split, a cut or an assembly.
    pub(in crate::project) input_file: String,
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
}

impl Project {
    pub(crate) fn set_object_name(&mut self, object: usize, name: String) {
        self.objects[object].name = name;
    }

    pub(crate) fn set_layer_config_ranges(&mut self, object: usize, ranges: Vec<LayerConfigRange>) {
        self.objects[object].layer_config_ranges = ranges;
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
            input_file: source_model_path.clone(),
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
        clone
    }

    pub fn id(&self) -> u32 {
        self.id
    }

    pub fn source_model_path(&self) -> &str {
        &self.source_model_path
    }

    pub(crate) fn input_file(&self) -> &str {
        &self.input_file
    }

    pub(crate) fn component_model_files(&self) -> &std::collections::BTreeSet<String> {
        &self.component_model_files
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// `ModelObject::is_cut()` (`Model.hpp:577` at v2.5.0): valid cut information is attached.
    pub fn is_cut(&self) -> bool {
        self.cut_identity.is_some()
    }

    pub fn module(&self) -> &str {
        &self.module
    }

    /// PrintApply.cpp:998 and PrintObjectSlice.cpp:1208–1210.
    pub(crate) fn is_mm_painted(&self, logical_filament_count: usize) -> bool {
        logical_filament_count > 1
            && self
                .volumes
                .iter()
                .any(|v| !v.mesh().mmu_segmentation_facets.mapping.is_empty())
    }

    pub(crate) fn is_fuzzy_skin_painted(&self) -> bool {
        self.volumes
            .iter()
            .any(|volume| !volume.mesh().fuzzy_skin_facets.mapping.is_empty())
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

    pub(crate) fn cut_identity(&self) -> Option<crate::project::CutIdentity> {
        self.cut_identity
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
}
