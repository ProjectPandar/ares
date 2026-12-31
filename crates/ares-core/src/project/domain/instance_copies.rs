//! The model's objects and instances edited by the plater's "Add instance" / "Remove instance"
//! (`ModelObject::add_instance()` / `delete_last_instance`, `Model.cpp:1554-1563, 1591-1594` at
//! v2.5.0-beta `345efec64`) and "Delete" (`Model::delete_object`, `:672-679`). See
//! `docs/architecture/web-plater-instance-copies.md` and `web-plater-delete-object.md`.

use super::plater_edits::object_offset;
use super::{Project, ProjectInstance};
use crate::Transform3d;

impl Project {
    /// Appends a default instance (`new ModelInstance(this)`: printable; Auto Drop is the object's,
    /// `Model.hpp:405`) with `transform`,
    /// `instance_id` and `identify_id` as its export identity. Its imported copy keeps the
    /// object's frame offset, instance 0's, as `set_instance_transform` keeps every instance's.
    pub(crate) fn add_instance(
        &mut self,
        object: usize,
        transform: Transform3d,
        [instance_id, identify_id]: [u32; 2],
    ) {
        let object = &mut self.objects[object];
        let first = &object.instances[0];
        let frame = object
            .import_instances
            .iter()
            .find(|imported| imported.instance_id == first.instance_id)
            .map(|imported| object_offset(first.transform, imported.transform));
        let instance = ProjectInstance::new(
            [object.id, instance_id, identify_id],
            true,
            first.auto_drop,
            transform,
        );
        if let Some(frame) = frame {
            object.import_instances.push(ProjectInstance {
                transform: transform.translated(frame),
                ..instance.clone()
            });
        }
        object.instances.push(instance);
    }

    /// Appends a copy of `source` (`ModelObject::add_instance(const ModelInstance&)`): the source
    /// instance's fields under fresh ids, with its imported copy keeping the object's frame offset.
    pub(crate) fn add_instance_copy(
        &mut self,
        object: usize,
        source: usize,
        [instance_id, identify_id]: [u32; 2],
    ) {
        let object = &mut self.objects[object];
        let first = &object.instances[0];
        let frame = object
            .import_instances
            .iter()
            .find(|imported| imported.instance_id == first.instance_id)
            .map(|imported| object_offset(first.transform, imported.transform));
        let template = object.instances[source].clone();
        let instance = template.copy_with_identity([object.id, instance_id, identify_id]);
        if let Some(frame) = frame {
            let mut imported = instance.clone();
            imported.transform = instance.transform.translated(frame);
            object.import_instances.push(imported);
        }
        object.instances.push(instance);
    }

    /// `ModelObject::delete_volume(idx)`.
    pub(crate) fn delete_volume(
        &mut self,
        object: usize,
        volume: usize,
    ) -> Result<(), crate::SliceError> {
        let last_left = self.objects[object].volumes.len() == 2;
        self.objects[object].delete_volume(volume)?;
        if last_left {
            let id = self.next_volume_id;
            self.next_volume_id += 1;
            let volume = &mut self.objects[object].volumes[0];
            volume.id = id;
            volume.mesh_preparation.key = id as i32;
        }
        Ok(())
    }

    /// `Model::delete_object(idx)`.
    pub(crate) fn delete_object(&mut self, object: usize) {
        self.objects.remove(object);
    }

    /// "Delete All" (`delete_all_objects_from_model`, `Plater.cpp:10813, 10821`):
    /// `model.clear_objects()` and `model.plates_custom_gcodes.clear()`.
    pub(crate) fn delete_all_objects(&mut self) {
        self.objects.clear();
        self.plates_custom_gcodes.clear();
    }

    /// `ModelObject::delete_instance(idx)` (`Model.cpp:1583-1588`), with its imported copy: the
    /// later instances move down one index.
    pub(crate) fn delete_instance(&mut self, object: usize, instance: usize) {
        let object = &mut self.objects[object];
        let removed = object.instances.remove(instance);
        object
            .import_instances
            .retain(|imported| imported.instance_id != removed.instance_id);
    }

    /// `delete_last_instance`, with its imported copy.
    pub(crate) fn remove_last_instance(&mut self, object: usize) {
        let object = &mut self.objects[object];
        let removed = object.instances.pop().expect("an instance to remove");
        object
            .import_instances
            .retain(|imported| imported.instance_id != removed.instance_id);
    }
}
