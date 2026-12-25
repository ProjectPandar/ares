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

/// `Print` with its `Model` and that model's wipe tower.
const PRINT: u32 = 3;

/// The volumes and instances that an object constructed.
#[derive(Clone, Copy)]
pub(super) struct ObjectShape {
    volumes: usize,
    instances: usize,
}

impl From<&ProjectObject> for ObjectShape {
    fn from(object: &ProjectObject) -> Self {
        Self {
            volumes: object.volumes.len(),
            instances: object.instances.len(),
        }
    }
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
        self.0 += 6 + 8;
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
        objects: impl IntoIterator<Item = ObjectShape>,
        clones: u32,
        first_archive: Option<u32>,
    ) -> Self {
        // Each read return and vector insertion constructs a wipe tower.
        let mut ids = Self((Self::model_read().0 + 2) * count);
        for object in objects {
            ids.add_loaded_object(object);
        }
        // Each pre-merge clone also gets a layer height profile (Model.cpp:1346–1354).
        ids.0 += clones;
        // Reallocation copies previously loaded models, one wipe tower per copy.
        let mut copied = 0;
        let mut capacity = 1;
        while capacity < count {
            copied += capacity;
            capacity *= 2;
        }
        // The first discarded archive starts the backup manager, which owns a
        // model and wipe tower (Model.cpp:231–237, bbs_3mf.cpp:9211–9213,9560,9774–9776).
        let backup = first_archive.is_some_and(|i| i < capacity / 2);
        // The merged Model owns an ID and wipe tower (OrcaSlicer.cpp:4040–4055).
        Self(ids.0 + copied + 2 * u32::from(backup) + 2)
    }

    /// Mesh files loaded for `--assemble`; two or more are merged into one model first
    /// (`OrcaSlicer.cpp:4038-4056`).
    pub(super) fn assembled_meshes(count: u32) -> Self {
        let mesh = ObjectShape {
            volumes: 1,
            instances: 1,
        };
        if count == 1 {
            return Self::loaded_model([mesh]);
        }
        let meshes = std::iter::repeat_n(mesh, count as usize);
        let mut ids = Self::cli_merge(count, meshes.clone(), 0, None);
        for object in meshes {
            ids.add_loaded_object(object);
            ids.add_layer_height_profile();
        }
        // The merged model's vector insertion, and the model with its wipe tower in the backup
        // manager that the first discarded model starts (`Model.cpp:231-237`).
        Self(ids.0 + 1 + 2)
    }

    /// The archive loaded for `--assemble`, with a plate and its print for each saved plate
    /// (`PartPlate.cpp:8546-8550`).
    pub(super) fn assembled_archive(project: &super::Project) -> Self {
        let mut ids = Self::loaded_model(project.objects.iter().map(ObjectShape::from));
        ids.add_import_skips(project.import_skipped_ids);
        if project.cli_plate_data_src_present {
            ids.0 += (1 + PRINT) * project.plates.len() as u32;
        }
        ids
    }

    fn loaded_model(objects: impl IntoIterator<Item = ObjectShape>) -> Self {
        let mut ids = Self::model_read();
        for object in objects {
            ids.add_loaded_object(object);
        }
        // The read return and the vector insertion each construct a wipe tower.
        Self(ids.0 + 2)
    }

    /// The instance that `--assemble` adds before it copies the volumes, which keep their IDs.
    pub(super) fn assembled_instance(&mut self) -> u32 {
        // The plate list, its unprintable plate, and the first plate with its print
        // (`OrcaSlicer.cpp:4348`, `PartPlate.cpp:5966-5994`).
        self.0 += 3 + PRINT;
        // The assembled model and its wipe tower (`OrcaSlicer.cpp:4922-4926`).
        self.0 += 2;
        self.add_object();
        self.add_instance()
    }

    /// The models that follow `--assemble` when its object is repeated: the backup manager's model
    /// and wipe tower, started by the replaced model (`Model.cpp:231-237`), the vector insertion's
    /// wipe tower, and `original_model` with its wipe tower (`OrcaSlicer.cpp:4934-4935,5627`).
    pub(super) fn start_duplicates(&mut self) {
        self.0 += 2 + 1 + 2;
    }

    /// `Model::add_object(const ModelObject&)` of an assembled object; returns its instance.
    pub(super) fn add_duplicate(&mut self, volumes: usize) -> u32 {
        self.add_object_volumes(volumes);
        let instance = self.add_instance();
        self.add_layer_height_profile();
        instance
    }

    /// A model of its own, such as the one that reads an OBJ of an assemble list.
    pub(super) fn add_model(&mut self) {
        self.0 += 2;
    }

    /// `Model::add_object(const ModelObject&)` of an object without instances; a clone also
    /// renews the layer height profile a second time (`Model.cpp:1346-1354`).
    pub(super) fn add_mesh_clone(&mut self) {
        self.add_object_volumes(1);
        self.add_layer_height_profile();
    }

    fn add_loaded_object(&mut self, object: ObjectShape) {
        self.add_object_volumes(object.volumes);
        self.0 += object.instances as u32;
    }

    pub(super) fn instance_label(&mut self, instance: &super::ProjectInstance, first: bool) -> u32 {
        if first {
            return self.add_instance();
        }
        instance
            .saved_identify_id()
            .filter(|&id| id != 0)
            .unwrap_or_else(|| self.add_instance())
    }

    pub(super) fn add_object_volumes(&mut self, count: usize) {
        self.add_object();
        for _ in 0..count {
            self.add_volume();
        }
    }

    pub(super) fn add_import_skips(&mut self, ids: u32) {
        self.0 += ids;
    }
}

impl super::Project {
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
