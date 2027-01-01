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
    pub(crate) name: String,
    pub(super) module: String,
    pub(super) object_overrides: ObjectOptionOverrides,
    pub(super) region_overrides: RegionOptionOverrides,
    pub(super) layer_config_ranges: Vec<LayerConfigRange>,
    pub(super) layer_height_profile: Vec<f64>,
    pub(crate) volumes: Vec<ProjectVolume>,
    pub(crate) instances: Vec<ProjectInstance>,
    pub(crate) import_instances: Vec<ProjectInstance>,
    pub(in crate::project) brim_points: Vec<crate::project::brim_ear_points::BrimPoint>,
    /// `ModelObject::cut_connectors`: connectors edited before the cut (`Model.hpp:430`).
    pub(in crate::project) cut_connectors: Vec<crate::project::CutConnector>,
    /// The ModelConfig keys the plater set (`Some`) or erased (`None`) since the load.
    pub(crate) config_edits: std::collections::BTreeMap<String, Option<String>>,
    /// Set on the copies of the other-vendor instance split
    /// (`bbs_3mf.cpp:2173`): the object IDs the importer spent on discarded
    /// instances while it built the copy.
    pub(in crate::project) split_allocation: Option<u32>,
    /// `ModelObject::origin_translation` accumulated by the non-3MF window load.
    pub(in crate::project) origin_translation: crate::Point3d,
}

impl ProjectObject {
    /// `ModelObject::delete_volume` (`Model.cpp:1476-1490`): the last volume's matrix goes into
    /// every instance.
    pub(crate) fn collapse_single_volume_into_instances(&mut self, new_volume_id: u32) {
        let volume = &mut self.volumes[0];
        let matrix = volume.transform();
        for instance in &mut self.instances {
            instance.transform = instance.transform.then(matrix);
        }
        volume.id = new_volume_id;
        volume.set_transform(crate::Transform3d::IDENTITY);
    }

    /// `ModelObject::delete_volume` (`Model.cpp:1470-1495`) plus the
    /// `ObjectList::del_subobject_from_object` (`GUI_ObjectList.cpp:3071-3092`)
    /// settings transfer and `changed_object` (`:3109`, `Plater.cpp:22371-22377`).
    pub(crate) fn delete_volume(
        &mut self,
        index: usize,
        new_volume_id: u32,
    ) -> Result<(), crate::SliceError> {
        let (options, slot) = if self.volumes.len() == 2 {
            let remaining = &self.volumes[usize::from(index == 0)];
            (Some(remaining.part_options()?), remaining.filament())
        } else {
            (None, None)
        };
        self.volumes.remove(index);
        if self.volumes.len() == 1 {
            let volume = &mut self.volumes[0];
            volume.region_overrides = RegionOptionOverrides::default();
            volume.other_options.clear();
            volume.config_edits.clear();
            self.collapse_single_volume_into_instances(new_volume_id);
            let options = options.unwrap();
            for (key, value) in &options {
                self.set_option(key, Some(value))?;
            }
            if let Some(slot) = slot {
                self.region_overrides.extruder = Some(crate::OrcaInt(slot));
                self.config_edits
                    .insert("extruder".to_owned(), Some(slot.to_string()));
            }
        }
        self.ensure_on_bed_allow_negative_z();
        self.import_instances = self.instances.clone();
        for volume in &mut self.volumes {
            volume.reset_live_mesh_preparation();
        }
        Ok(())
    }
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
            cut_connectors: Vec::new(),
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

    pub fn cut_connectors(&self) -> &[crate::project::CutConnector] {
        &self.cut_connectors
    }

    pub(crate) fn cut_connectors_mut(&mut self) -> &mut Vec<crate::project::CutConnector> {
        &mut self.cut_connectors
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

    /// `ModelObject::has_connectors()`: any volume carries cut connector information.
    pub fn has_connectors(&self) -> bool {
        self.volumes
            .iter()
            .any(|volume| volume.cut_connector.is_some())
    }

    /// `GLGizmoSimplify::add_simplify_suggestion_notification`: exactly one volume with at
    /// least 1,000,000 triangles.
    pub fn simplify_suggestion(&self) -> bool {
        self.volumes.len() == 1
            && self.volumes[0].mesh().triangles().len()
                >= crate::model::SIMPLIFY_SUGGESTION_TRIANGLES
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

#[cfg(test)]
mod tests;
