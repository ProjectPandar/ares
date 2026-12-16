//! Fresh import constructor contributions to `ObjectBase::s_last_id`
//! (`ObjectID.hpp:76–87`, `Model.hpp:582–588`, `Model.cpp:331`).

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

    pub(super) fn cli_stl_read() -> (Self, u32) {
        let mut read = Self::model_read();
        read.add_object();
        read.add_volume();
        let first_instance = read.add_instance();
        read.0 += 1; // Read return constructs a wipe tower.
        (read, first_instance)
    }

    pub(super) fn cli_merge(count: u32, clones: u32) -> Self {
        let (read, _) = Self::cli_stl_read();
        let mut clone = Self(0);
        clone.clone_stl_instance();
        // Vector insertion moves each model. Reallocation copies previously
        // loaded models. Each move and copy constructs a wipe tower.
        let mut copied = 0;
        let mut capacity = 1;
        while capacity < count {
            copied += capacity;
            capacity *= 2;
        }
        // The merged Model owns an ID and wipe tower (OrcaSlicer.cpp:4040–4055).
        Self((read.0 + 1) * count + clone.0 * clones + copied + 2)
    }

    pub(super) fn add_object_volumes(&mut self, count: usize) {
        self.add_object();
        for _ in 0..count {
            self.add_volume();
        }
    }

    fn clone_stl_instance(&mut self) -> u32 {
        // ModelObject::assign_new_unique_ids_recursive (Model.cpp:1346–1354).
        self.add_object_volumes(1);
        let instance = self.add_instance();
        self.add_layer_height_profile();
        instance
    }
}
