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

use super::plater_edits::object_offset;
use super::{Project, ProjectInstance, Transform3d};
use std::collections::BTreeSet;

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

    /// `Model::add_object(const ModelObject&)` for fill-bed copies: exact model fields, fresh
    /// object/volume/identify ids, instances copied field-for-field, and imported copies keeping
    /// each instance's loaded frame.
    pub(crate) fn append_fill_object(&mut self, source: usize, identify_base: u32) -> usize {
        let source_instances = self.objects[source].instances.clone();
        let source_imports = self.objects[source].import_instances.clone();
        let source_id = self.objects[source].id;
        let mut clone = self.objects[source].clone();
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
        clone.id = object_id;
        clone.instances = source_instances
            .iter()
            .enumerate()
            .map(|(index, instance)| {
                instance.copy_with_identity([
                    object_id,
                    instance.instance_id,
                    identify_base.saturating_add(index as u32),
                ])
            })
            .collect();
        clone.import_instances = if source_imports.is_empty() {
            Vec::new()
        } else {
            clone
                .instances
                .iter()
                .filter_map(|instance| {
                    let source_instance = source_instances
                        .iter()
                        .find(|item| item.instance_id == instance.instance_id())?;
                    let source_import = source_imports
                        .iter()
                        .find(|item| item.instance_id == instance.instance_id())?;
                    let frame =
                        object_offset(source_instance.transform(), source_import.transform());
                    let mut imported = instance.clone();
                    imported.transform = instance.transform().translated(frame);
                    Some(imported)
                })
                .collect()
        };
        self.objects.push(clone);
        for model in &mut self.models {
            if let Some(position) = model.object_ids.iter().position(|id| *id == source_id) {
                model.object_ids.insert(position + 1, object_id);
            }
        }
        self.objects.len() - 1
    }

    /// `PartPlate::duplicate_all_instance` (`PartPlate.cpp:4785-4849`):
    /// duplicates the selected plate's instances `duplicate_count` times and
    /// gives every printable plate instance a fresh loaded label.
    pub(crate) fn duplicate_plate_instances(
        &mut self,
        plate: usize,
        duplicate_count: u32,
        skip_objects: &[i32],
    ) {
        if duplicate_count == 0 {
            return;
        }
        let Some(records) = self.plates.get(plate).map(|p| p.instances().to_vec()) else {
            return;
        };
        let skip_ids: BTreeSet<u32> = skip_objects
            .iter()
            .filter_map(|&id| u32::try_from(id).ok())
            .collect();
        let mut next_label = self
            .objects
            .iter()
            .flat_map(|object| object.instances.iter())
            .filter_map(|instance| instance.saved_identify_id())
            .max()
            .unwrap_or_default()
            .saturating_add(1);
        let mut fresh_label = || {
            while skip_ids.contains(&next_label) {
                next_label = next_label.saturating_add(1);
            }
            let label = next_label;
            next_label = next_label.saturating_add(1);
            label
        };

        let mut entries = records.clone();
        let ordered = self.plate_instance_order(&records);
        for &(_, object, instance) in &ordered {
            let skipped = self.objects[object].instances[instance]
                .saved_identify_id()
                .is_some_and(|id| skip_ids.contains(&id));
            if skipped {
                self.objects[object].instances[instance].printable = false;
                continue;
            }
            let source_name = self.objects[object].name.clone();
            for copy in 1..=duplicate_count {
                self.duplicate_plate_instance(
                    (object, &source_name, copy),
                    &mut entries,
                    &mut fresh_label,
                );
            }
        }

        let plate_entries = self.plate_instance_order(&entries);
        for (record, object, instance) in plate_entries {
            if !self.objects[object].instances[instance].printable {
                continue;
            }
            let label = fresh_label();
            self.relabel_instance(object, instance, label);
            entries[record][2] = label;
        }
        self.replace_plate_instances(plate, entries);
    }

    fn plate_instance_order(&self, records: &[[u32; 3]]) -> Vec<(usize, usize, usize)> {
        let mut ordered: Vec<_> = records
            .iter()
            .enumerate()
            .filter_map(|(record, entry)| {
                let object = self.objects.iter().position(|o| o.id == entry[0])?;
                let instance = self.objects[object]
                    .instances
                    .iter()
                    .position(|i| i.instance_id == entry[1])?;
                Some((record, object, instance))
            })
            .collect();
        ordered.sort_by_key(|&(_, object, instance)| (object, instance));
        ordered
    }

    fn duplicate_plate_instance(
        &mut self,
        (object, source_name, copy): (usize, &str, u32),
        entries: &mut Vec<[u32; 3]>,
        fresh_label: &mut impl FnMut() -> u32,
    ) {
        let appended = self.append_clone_object(object, 0);
        self.objects[appended].name = format!("{source_name}_{copy}");
        for instance in &mut self.objects[appended].instances {
            instance.set_loaded_label(fresh_label());
        }
        self.objects[appended].import_instances = self.objects[appended].instances.clone();
        let clone_id = self.objects[appended].id;
        entries.extend(self.objects[appended].instances.iter().map(|instance| {
            [
                clone_id,
                instance.instance_id(),
                instance
                    .saved_identify_id()
                    .unwrap_or_else(|| instance.labeled_id()),
            ]
        }));
    }

    fn relabel_instance(&mut self, object: usize, instance: usize, label: u32) {
        let instance_id = {
            let entry = &mut self.objects[object].instances[instance];
            entry.set_loaded_label(label);
            entry.instance_id()
        };
        if let Some(imported) = self.objects[object]
            .import_instances
            .iter_mut()
            .find(|imported| imported.instance_id == instance_id)
        {
            imported.set_loaded_label(label);
        }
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
