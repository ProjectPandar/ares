//! Native `Model::add_object(const ModelObject&)` (`Model.cpp:649-670`):
//! `ModelObject::new_clone` (`Model.hpp:152-172`) over the clipboard
//! snapshot `Selection::copy_to_clipboard` leaves (`Selection.cpp:2113-2162`),
//! as `Selection::paste_objects_from_clipboard` appends it
//! (`Selection.cpp:3322`). The clipboard stage's fresh-object defaults
//! are the reset: module name empty, cut identity invalid (and the
//! object cut connectors, which neither stage copies, stay the Rust
//! clone's cleared identity), backup id none. Object and volume ids
//! are minted fresh (`assign_new_unique_ids_recursive`,
//! `Model.cpp:1346-1354`), instance identify ids fresh (the export
//! identity `next_identify_id` stands in for), names verbatim.

use super::{Project, ProjectInstance, Transform3d};

impl Project {
    /// Appends an exact copy of the object at `source` under fresh
    /// object, volume and identify ids, instances verbatim (the
    /// paste appends before it places, `Selection.cpp:3322`).
    /// `identify_base` is the first fresh identify id. Returns the
    /// new object's index.
    pub(crate) fn append_clone_object(&mut self, source: usize, identify_base: u32) -> usize {
        let mut clone = self
            .objects
            .get(source)
            .expect("clone source object")
            .clone();
        clone.module = String::new();
        clone.cut_identity = None;
        clone.backup_id = None;
        let object_id = self
            .objects
            .iter()
            .map(|object| object.id)
            .max()
            .unwrap_or_default()
            .saturating_add(1);
        let mut next_volume_id = self
            .objects
            .iter()
            .flat_map(|object| object.volumes.iter().map(|volume| volume.id))
            .max()
            .unwrap_or_default()
            .saturating_add(1);
        for volume in &mut clone.volumes {
            volume.id = next_volume_id;
            next_volume_id = next_volume_id.saturating_add(1);
        }
        let source_id = clone.id;
        clone.id = object_id;
        let instances: Vec<ProjectInstance> = clone
            .instances
            .iter()
            .enumerate()
            .map(|(index, instance)| {
                let transform = instance.transform;
                let assemble_offset = instance
                    .assemble()
                    .map_or([0.0, 0.0, 0.0], |(_, offset)| offset);
                let mut cloned = ProjectInstance::new(
                    [
                        object_id,
                        instance.instance_id,
                        identify_base.saturating_add(index as u32),
                    ],
                    instance.printable,
                    instance.auto_drop,
                    transform,
                );
                cloned.set_assemble((transform, assemble_offset));
                cloned
            })
            .collect();
        clone.instances = instances;
        clone.import_instances = clone.instances.clone();
        self.objects.push(clone);
        for model in &mut self.models {
            if let Some(position) = model.object_ids.iter().position(|id| *id == source_id) {
                model.object_ids.insert(position + 1, object_id);
            }
        }
        self.objects.len() - 1
    }

    /// Places an appended clone: every instance takes the one
    /// `displacement` offset (`Selection.cpp:3343-3349`), its assemble
    /// frame reset to the new transformation.
    pub(crate) fn apply_clone_displacement(&mut self, object: usize, displacement: [f64; 3]) {
        let instances: Vec<ProjectInstance> = self.objects[object]
            .instances
            .iter()
            .map(|instance| {
                let transform = with_offset(instance.transform, displacement);
                let assemble_offset = instance
                    .assemble()
                    .map_or([0.0, 0.0, 0.0], |(_, offset)| offset);
                let mut placed = instance.clone();
                placed.transform = transform;
                placed.set_assemble((transform, assemble_offset));
                placed
            })
            .collect();
        self.objects[object].instances = instances;
        self.objects[object].import_instances = self.objects[object].instances.clone();
    }
}

fn with_offset(transform: Transform3d, offset: [f64; 3]) -> Transform3d {
    let mut rows = *transform.as_matrix();
    rows[0][3] = offset[0];
    rows[1][3] = offset[1];
    rows[2][3] = offset[2];
    Transform3d::from_rows(rows)
}
