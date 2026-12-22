use super::{
    LayerConfigRange, ObjectOptionOverrides, Project, ProjectInstance, ProjectObject,
    ProjectVolume, RegionOptionOverrides,
};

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
