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

use super::object_id::ObjectIdCounter;
use super::plater_edits::object_offset;
use super::{Project, ProjectInstance};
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
        let object_id = self.allocate_object_id();
        let first_volume_id = self.allocate_volume_ids(clone.volumes.len());
        for (index, volume) in clone.volumes.iter_mut().enumerate() {
            volume.id = first_volume_id.saturating_add(index as u32);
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
        // `Model::add_object` (Model.cpp:656-668): the copy takes over the source's backup id, the
        // source gets the next free one when it is saved.
        self.number_object_backups();
        let backup_id = self.objects[source].backup_id.take();
        let source_instances = self.objects[source].instances.clone();
        let source_imports = self.objects[source].import_instances.clone();
        let source_id = self.objects[source].id;
        let mut clone = self.objects[source].clone();
        clone.backup_id = backup_id;
        let object_id = self.allocate_object_id();
        let first_volume_id = self.allocate_volume_ids(clone.volumes.len());
        for (index, volume) in clone.volumes.iter_mut().enumerate() {
            volume.id = first_volume_id.saturating_add(index as u32);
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

    /// `PartPlate::duplicate_all_instance` for a selected saved plate before
    /// actions that observe the duplicated model (e.g. `--info`).
    pub fn duplicate_cli_selected_plate(
        &mut self,
        plate: u32,
        repetitions: i32,
        skip_objects: &[i32],
    ) {
        if repetitions <= 1 {
            return;
        }
        if let Some(index) = self.plates.iter().position(|p| p.id() == plate) {
            self.duplicate_plate_instances(index, (repetitions - 1) as u32, skip_objects);
        }
    }

    /// `PartPlate::duplicate_all_instance` (`PartPlate.cpp:4785-4849`):
    /// duplicates the selected plate's instances `duplicate_count` times and
    /// gives every printable plate instance a fresh loaded label. Returns the source object
    /// index of each appended object.
    pub(crate) fn duplicate_plate_instances(
        &mut self,
        plate: usize,
        duplicate_count: u32,
        skip_objects: &[i32],
    ) -> Vec<usize> {
        let mut sources = Vec::new();
        if duplicate_count == 0 {
            return sources;
        }
        let Some(records) = self.plates.get(plate).map(|p| p.instances().to_vec()) else {
            return sources;
        };
        let skip_ids: BTreeSet<u32> = skip_objects
            .iter()
            .filter_map(|&id| u32::try_from(id).ok())
            .collect();
        let assembled = self.is_cli_assembled();
        let mut runtime_ids = if assembled {
            self.objects
                .iter()
                .map(|object| {
                    object
                        .instances()
                        .iter()
                        .map(ProjectInstance::labeled_id)
                        .collect()
                })
                .collect()
        } else {
            self.import_instance_ids()
        };
        let mut counter = if assembled {
            let original_label = self
                .objects
                .first()
                .and_then(|object| object.instances().first())
                .map_or(0, ProjectInstance::labeled_id);
            // `OrcaSlicer.cpp:5627,5635`: after the assembled instance id L,
            // `original_model`, the moved `m_models` wipe tower and the backup
            // manager's `m_temp_model` allocate five more ids before cloning.
            ObjectIdCounter::loaded(original_label.saturating_add(5))
        } else {
            ObjectIdCounter::saved_arrange(self)
        };

        let mut entries = records.clone();
        let ordered: Vec<(usize, usize)> = if self.cli_assembled_plate_entries.is_empty() {
            self.plate_instance_order(&records)
                .into_iter()
                .map(|(_, object, instance)| (object, instance))
                .collect()
        } else {
            self.cli_assembled_plate_entries.clone()
        };
        for (object, instance) in ordered {
            if object >= self.objects.len() || instance >= self.objects[object].instances.len() {
                continue;
            }
            let skipped = self.objects[object].instances[instance]
                .saved_identify_id()
                .is_some_and(|id| skip_ids.contains(&id));
            if skipped {
                self.objects[object].instances[instance].printable = false;
                continue;
            }
            let source_name = self.objects[object].name.clone();
            for copy in 1..=duplicate_count {
                sources.push(object);
                let ids = self.duplicate_plate_instance(
                    (object, &source_name, copy),
                    &mut entries,
                    &mut counter,
                );
                runtime_ids.push(ids);
            }
        }

        let plate_entries = self.plate_instance_order(&entries);
        for (record, object, instance) in plate_entries {
            if !self.objects[object].instances[instance].printable {
                continue;
            }
            let mut label = runtime_ids[object][instance];
            while skip_ids.contains(&label) {
                label += 1;
            }
            self.relabel_instance(object, instance, label);
            entries[record][2] = label;
        }
        self.replace_plate_instances(plate, entries);
        sources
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
        counter: &mut ObjectIdCounter,
    ) -> Vec<u32> {
        let assemble: Vec<_> = self.objects[object]
            .instances
            .iter()
            .map(|instance| instance.assemble.clone())
            .collect();
        let appended = self.append_clone_object(object, 0);
        for (instance, assemble) in self.objects[appended].instances.iter_mut().zip(assemble) {
            instance.assemble = assemble;
        }
        self.objects[appended].name = format!("{source_name}_{copy}");
        let object = &mut self.objects[appended];
        let first = counter.copy_object(object.volumes.len(), object.instances.len());
        let ids: Vec<u32> = (first..).take(object.instances.len()).collect();
        for (instance, &id) in object.instances.iter_mut().zip(&ids) {
            instance.set_loaded_label(id);
        }
        object.import_instances = object.instances.clone();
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
        ids
    }

    /// The `ObjectBase` ids of the loaded instances: the importer allocates every object
    /// with its instances before the volumes (`bbs_3mf.cpp:2202-2221`).
    fn import_instance_ids(&self) -> Vec<Vec<u32>> {
        let mut ids = ObjectIdCounter::model_read();
        let mut skipped = 0;
        self.objects
            .iter()
            .enumerate()
            .map(|(index, object)| {
                let before = self.import_skipped_ids.get(index).copied().unwrap_or(0);
                ids.add_import_skips(before - skipped);
                skipped = before;
                ids.add_object();
                object
                    .instances
                    .iter()
                    .map(|_| ids.add_instance())
                    .collect()
            })
            .collect()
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
}
