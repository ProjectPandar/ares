//! Fresh import constructor contributions to `ObjectBase::s_last_id`
//! (`ObjectID.hpp:76–87`, `Model.hpp:582–588`, `Model.cpp:331`).

use super::{ProjectDocuments, ProjectModel, ProjectObject};

pub(super) fn initial_ids(
    models: &[ProjectModel],
    objects: &[ProjectObject],
    documents: &ProjectDocuments,
) -> (u32, u32) {
    let next_object_id = models
        .iter()
        .flat_map(|model| model.object_ids.iter().copied())
        .chain(objects.iter().map(ProjectObject::id))
        .chain(
            documents
                .model_settings
                .objects
                .iter()
                .map(|settings| settings.id),
        )
        .max()
        .unwrap_or_default()
        .saturating_add(1);
    let next_volume_id = objects
        .iter()
        .flat_map(|object| object.volumes.iter().map(super::ProjectVolume::id))
        .chain(
            documents
                .model_settings
                .objects
                .iter()
                .flat_map(|settings| settings.parts.iter().map(|part| part.id)),
        )
        .max()
        .unwrap_or_default()
        .saturating_add(1);
    (next_object_id, next_volume_id)
}

pub(crate) struct ObjectIdCounter(u32);

impl ObjectIdCounter {
    pub(crate) const fn model_read() -> Self {
        // Outer CLI model/wipe tower, then read_from_file model/wipe tower.
        Self(2 + 2)
    }

    pub(crate) fn add_object(&mut self) {
        self.0 += 3;
    }

    pub(crate) fn add_volume(&mut self) {
        // Volume/config/four facets, plus eight displacement facets (Model.hpp:903–935).
        self.0 += Self::volume_ids(1);
    }

    pub(super) const fn volume_ids(count: usize) -> u32 {
        (6 + 8) * count as u32
    }

    pub(crate) fn add_instance(&mut self) -> u32 {
        self.0 += 1;
        self.0
    }

    pub(crate) fn add_layer_height_profile(&mut self) {
        self.0 += 1;
    }

    pub(super) fn cli_merge(
        count: u32,
        objects: &[super::ProjectObject],
        clones: u32,
        first_archive: Option<u32>,
    ) -> Self {
        // Each read return and vector insertion constructs a wipe tower.
        let mut ids = Self((Self::model_read().0 + 2) * count);
        for object in objects {
            ids.add_object_volumes(object.volumes.len());
            ids.0 += object.instances.len() as u32;
        }
        // Each pre-merge clone also gets a layer height profile (Model.cpp:1346–1354).
        ids.0 += clones;
        let (copied, capacity) = Self::reallocation_copies(count);
        // The first discarded archive starts the backup manager, which owns a
        // model and wipe tower (Model.cpp:231–237, bbs_3mf.cpp:9211–9213,9560,9774–9776).
        let backup = first_archive.is_some_and(|i| i < capacity / 2);
        // The merged Model owns an ID and wipe tower (OrcaSlicer.cpp:4040–4055).
        Self(ids.0 + copied + 2 * u32::from(backup) + 2)
    }

    pub(super) const fn loaded(value: u32) -> Self {
        Self(value)
    }

    pub(super) fn add_model(&mut self) {
        // Model constructor id and its wipe tower id.
        self.0 += 2;
    }

    /// `construct_assemble_list` (`OrcaSlicer.cpp:823-832`): `Model model` (+2) and
    /// `Model temp_model` (+2).
    pub(crate) const fn assemble_list() -> Self {
        Self(2 + 2)
    }

    /// `temp_model.add_object(name, path, mesh)` (`OrcaSlicer.cpp:890`): 1 object + 1 volume.
    pub(crate) fn add_assemble_list_stl(&mut self) {
        self.add_object_volumes(1);
    }

    /// `Model obj_temp_model` (+2), `obj_temp_model.add_object` (+17), and
    /// `temp_model.add_object(*temp_object)` (+18) (`OrcaSlicer.cpp:926-951`).
    pub(crate) fn add_assemble_list_obj(&mut self) {
        self.add_model();
        self.add_object_volumes(1);
        self.add_assemble_list_clone();
    }

    /// `Model::add_object(const ModelObject&)` (`Model.cpp:649-656`): 1 object + 1 volume +
    /// layer height profile.
    pub(crate) fn add_assemble_list_clone(&mut self) {
        self.add_object_volumes(1);
        self.add_layer_height_profile();
    }

    pub(super) fn assemble_label(mut self, saved_plates: u32) -> u32 {
        // PartPlateList initializes one list/two plates and one Print (3 + 3),
        // then replaces each loaded saved plate with another PartPlate + Print.
        self.0 += 6 + 4 * saved_plates;
        self.add_model();
        self.add_object();
        self.add_instance()
    }

    fn add_instances(&mut self, object: &super::ProjectObject) {
        for _ in object.instances() {
            self.add_instance();
        }
    }

    /// Native `ModelVolume::id().id` at saved-project load (`bbs_3mf.cpp:2211-2219`):
    /// all root objects and build instances are constructed before the volume loop, and
    /// each `ModelVolume` construction consumes 14 ObjectBase ids (volume, config,
    /// four facet annotations and eight texture-displacement facet annotations,
    /// `Model.hpp:903-935`).
    pub(crate) fn loaded_volume_id(objects: &[super::ProjectObject], volume_ordinal: usize) -> u32 {
        let mut ids = Self::model_read();
        for _ in objects {
            ids.add_object();
        }
        for object in objects {
            ids.0 += object.instances().len() as u32;
        }
        ids.0 + 1 + Self::volume_ids(1) * volume_ordinal as u32
    }

    pub(crate) fn cli_loaded(
        count: u32,
        objects: &[super::ProjectObject],
        clones: u32,
        first_archive: Option<u32>,
    ) -> u32 {
        if count == 1 {
            let mut ids = Self::model_read();
            for object in objects {
                ids.add_object_volumes(object.volumes.len());
                ids.add_instances(object);
            }
            ids.0 += clones;
            // Read return and vector insertion construct one wipe tower each.
            return ids.0 + 2;
        }
        let mut ids = Self::cli_merge(count, objects, clones, first_archive);
        for object in objects {
            ids.add_object_volumes(object.volumes.len());
            ids.add_instances(object);
            ids.add_layer_height_profile();
        }
        ids.finish_merged_loaded(count, first_archive);
        ids.0
    }

    pub(super) fn finish_merged_loaded(&mut self, count: u32, first_archive: Option<u32>) {
        // Moving the merged Model into m_models constructs a new wipe tower.
        self.0 += 1;
        // When no archive started the backup manager earlier, clearing the old
        // models constructs its temporary Model and wipe tower here.
        let (_, capacity) = Self::reallocation_copies(count);
        if !first_archive.is_some_and(|i| i < capacity / 2) {
            self.0 += 2;
        }
    }

    pub(super) fn value(&self) -> u32 {
        self.0
    }

    fn reallocation_copies(count: u32) -> (u32, u32) {
        let mut copied = 0;
        let mut capacity = 1;
        while capacity < count {
            copied += capacity;
            capacity *= 2;
        }
        (copied, capacity)
    }

    pub(super) fn instance_label(
        &mut self,
        instance: &super::ProjectInstance,
        preserve_amf: bool,
        first: bool,
    ) -> u32 {
        if preserve_amf {
            return instance.labeled_id();
        }
        if first {
            return self.add_instance();
        }
        instance
            .saved_identify_id()
            .filter(|&id| id != 0)
            .unwrap_or_else(|| self.add_instance())
    }

    pub(crate) fn add_materials(&mut self, count: usize) {
        // `Model::add_material` (`Model.cpp:783-790`): ModelMaterial + ModelConfigObject.
        self.0 += count as u32 * 2;
    }

    pub(crate) fn add_object_volumes(&mut self, count: usize) {
        self.add_object();
        for _ in 0..count {
            self.add_volume();
        }
    }

    /// The ids before `PartPlate::duplicate_all_instance` (`OrcaSlicer.cpp:5677`)
    /// for a project scoped to one saved plate.
    pub(super) fn saved_arrange(project: &super::Project) -> Self {
        let mut ids = Self::model_read();
        for object in &project.objects {
            ids.add_object_volumes(object.volumes.len());
            ids.0 += object.instances.len() as u32;
        }
        ids.add_import_skips(project.import_skipped_ids.last().copied().unwrap_or(0));
        // The read return and the vector insertion construct a wipe tower each, then
        // PartPlateList with two plates (PartPlate.cpp:5966-5995), one plate with its
        // Print per saved plate (:6589-6605) and `original_model` (OrcaSlicer.cpp:5620).
        ids.0 += 2 + 6 + 4 * project.plates.len() as u32 + 2;
        ids
    }

    /// `Model::add_object(const ModelObject&)` (`Model.cpp:649-670,1267-1354`): the copy
    /// assigns the ids of its members and, after the instances, another layer height
    /// profile. Returns the id of the first instance.
    pub(crate) fn copy_object(&mut self, volumes: usize, instances: usize) -> u32 {
        self.add_object_volumes(volumes);
        let first_instance = self.0 + 1;
        self.0 += instances as u32;
        self.add_layer_height_profile();
        first_instance
    }

    pub(crate) fn add_import_skips(&mut self, ids: u32) {
        self.0 += ids;
    }
}

impl super::Project {
    pub(crate) fn set_cli_loaded_cursor(&mut self, saved_plate_count: u32) {
        self.cli_loaded_object_id = ObjectIdCounter::cli_loaded(1, self.objects(), 0, None);
        self.cli_saved_plate_count = saved_plate_count;
    }

    pub(crate) fn allocate_object_id(&mut self) -> u32 {
        let id = self.next_object_id;
        self.next_object_id = self.next_object_id.saturating_add(1);
        id
    }

    pub(crate) fn allocate_volume_ids(&mut self, count: usize) -> u32 {
        let first = self.next_volume_id;
        self.next_volume_id = self.next_volume_id.saturating_add(count as u32);
        first
    }

    pub(crate) fn next_volume_id(&self) -> u32 {
        self.next_volume_id
    }

    pub(crate) fn reserve_ids_above(&mut self, objects: &[ProjectObject]) {
        if let Some(max) = objects.iter().map(ProjectObject::id).max() {
            self.next_object_id = self.next_object_id.max(max.saturating_add(1));
        }
        if let Some(max) = objects
            .iter()
            .flat_map(|object| object.volumes.iter().map(|volume| volume.id))
            .max()
        {
            self.next_volume_id = self.next_volume_id.max(max.saturating_add(1));
        }
    }
}
