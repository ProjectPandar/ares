//! A loaded project with the plater edits applied: the instance
//! transformations and plate map the GUI holds after a move, rotate or plate
//! change, as its project export writes them (`bbs_3mf.cpp:7918, 8050-8073`).

use super::{PlateMetadata, Project};
use crate::plater::PlaterEdits;
use crate::project::filament_sequence::{FilamentSequences, PlateId};
use crate::project::model_settings::PlateSettings;
use crate::{OrcaFloat, OrcaFloats};
use crate::{Point3d, SliceError};

impl Project {
    /// Sets an instance's transformation. Its imported copy keeps the frame it was loaded in:
    /// `normalize_volume_offsets` moved a single volume's offset `v` into the loaded instance
    /// (`loaded = imported · T(v)`), so the import becomes `transform · T(-v)`.
    pub(crate) fn set_instance_transform(
        &mut self,
        object: usize,
        instance: usize,
        transform: crate::Transform3d,
    ) {
        let object = &mut self.objects[object];
        let loaded = &mut object.instances[instance];
        let (identity, previous) = (loaded.instance_id, loaded.transform);
        if previous == transform {
            return;
        }
        loaded.transform = transform;
        for imported in object
            .import_instances
            .iter_mut()
            .filter(|imported| imported.instance_id == identity)
        {
            imported.transform = transform.translated(object_offset(previous, imported.transform));
        }
    }

    /// Translates one volume in world space like `Selection::translate` with `local=false`
    /// (`Selection.cpp:1774-1789`): the displacement is mapped by the inverse of the
    /// instance matrix without its offset, then added to the volume offset.
    pub(crate) fn translate_volume(
        &mut self,
        object: usize,
        instance: usize,
        volume: usize,
        displacement: [f64; 3],
    ) -> Result<(), SliceError> {
        let inverse = self.objects[object].instances[instance]
            .transform()
            .without_translation()
            .try_inverse_affine()
            .ok_or_else(|| {
                SliceError::InvalidInput("instance transform is not invertible".to_string())
            })?;
        let local = inverse.transform_point(Point3d::new(
            displacement[0],
            displacement[1],
            displacement[2],
        ));
        let object = &mut self.objects[object];
        let volume = &mut object.volumes[volume];
        volume.transform = volume.transform.pretranslated(local);
        volume.reset_live_mesh_preparation();
        object.import_instances = object.instances.clone();
        Ok(())
    }

    /// Replaces one volume's transformation and refreshes its prepared mesh copy
    /// (`GLCanvas3D::do_scale` / `do_rotate` Volume mode).
    pub(crate) fn set_volume_transform(
        &mut self,
        object: usize,
        volume: usize,
        transform: crate::Transform3d,
    ) {
        let object = &mut self.objects[object];
        let vol = &mut object.volumes[volume];
        if vol.transform == transform {
            return;
        }
        vol.transform = transform;
        vol.reset_live_mesh_preparation();
        object.import_instances = object.instances.clone();
    }

    /// Sets one instance's `printable` flag (`ModelInstance::printable`,
    /// `Model.hpp:1432`); indices are validated by the caller.
    pub(crate) fn set_instance_printable(
        &mut self,
        object: usize,
        instance: usize,
        printable: bool,
    ) {
        self.objects[object].instances[instance].printable = printable;
    }

    /// Sets every instance's `printable` flag of an object; indices are
    /// validated by the caller.
    pub(crate) fn set_object_printable(&mut self, object: usize, printable: bool) {
        for instance in &mut self.objects[object].instances {
            instance.printable = printable;
        }
    }

    /// Sets every instance's `auto_drop` carrier of an object (the one
    /// shared `ModelObject::auto_drop` flag, `Model.hpp:405`); indices
    /// are validated by the caller.
    pub(crate) fn set_object_auto_drop(&mut self, object: usize, auto_drop: bool) {
        for instance in &mut self.objects[object].instances {
            instance.auto_drop = auto_drop;
        }
    }

    /// Sets each listed instance's transformation and, with a plate list,
    /// replaces the plates; per-plate documents follow their source plate,
    /// while `Model::plates_custom_gcodes` stays keyed by plate index
    /// (`PartPlateList::delete_plate`, `PartPlate.cpp:4554-4660`, leaves it)
    /// and takes the slider's committed sets (`Plater.cpp:8200`).
    pub(crate) fn apply_plater_edits(&mut self, edits: &PlaterEdits) {
        for id in &edits.deleted_objects {
            if let Some(object) = self.objects.iter().position(|o| o.id() == *id) {
                self.delete_object(object);
            }
        }
        if let Some(order) = &edits.object_order {
            self.order_objects(order);
        }
        for (object_id, order) in &edits.volume_order {
            let Some(object) = self.objects.iter_mut().find(|o| o.id() == *object_id) else {
                continue;
            };
            object.volumes.sort_by_key(|volume| {
                order
                    .iter()
                    .position(|id| *id == volume.id())
                    .unwrap_or(usize::MAX)
            });
        }
        for object in &mut self.objects {
            if let Some(profile) = edits.layer_height_profiles.get(&object.id()) {
                object.set_layer_height_profile(profile.clone());
            }
            if let Some(points) = edits.brim_points.get(&object.id()) {
                object.set_brim_points(points.clone());
            }
            if let Some(ranges) = edits.layer_config_ranges.get(&object.id()) {
                object.set_layer_config_ranges(ranges.clone());
            }
            for (key, value) in edits.object_config.get(&object.id()).into_iter().flatten() {
                object
                    .set_option(key, value.as_deref())
                    .expect("the object tab validated the edit");
            }
        }
        for ((object_id, volume_id), changes) in &edits.volume_config {
            let Some(object) = self
                .objects
                .iter_mut()
                .find(|object| object.id() == *object_id)
            else {
                continue;
            };
            let Some(volume) = object
                .volumes
                .iter_mut()
                .find(|volume| volume.id() == *volume_id)
            else {
                continue;
            };
            for (key, value) in changes {
                volume
                    .set_option(key, value.as_deref())
                    .expect("the part tab validated the edit");
            }
        }
        for &change in &edits.slot_remaps {
            self.remap_slot_references(change);
        }
        // The edits hold the live ticks, which the slot changes already renumbered
        // (Plater.cpp:21504-21519 renumbers them once).
        if let Some(gcodes) = &edits.plate_custom_gcodes {
            self.plates_custom_gcodes = gcodes.clone();
        }
        self.replay_filament_edits(&edits.filament);
        self.replay_paint_edits(&edits.paint);
        for change in &edits.instances {
            let Some(object) = self.objects.iter().position(|o| o.id() == change.object_id) else {
                continue;
            };
            while let Some(gone) = self.objects[object]
                .instances
                .iter()
                .position(|instance| !change.kept.contains(&instance.instance_id))
            {
                self.delete_instance(object, gone);
            }
            for &(ids, transform) in &change.copies {
                self.add_instance(object, transform, ids);
            }
        }
        let updates =
            self.objects
                .iter()
                .enumerate()
                .flat_map(|(object_index, object)| {
                    object.instances.iter().enumerate().filter_map(
                        move |(instance_index, instance)| {
                            edits
                                .transform(object.id(), instance.instance_id)
                                .map(|transform| (object_index, instance_index, transform))
                        },
                    )
                })
                .collect::<Vec<_>>();
        for (object, instance, transform) in updates {
            self.set_instance_transform(object, instance, transform);
        }
        for object in &edits.added_objects {
            if let Some(existing) = self
                .objects
                .iter()
                .position(|current| current.id() == object.id())
            {
                // An object split to parts keeps its loaded id; the edited
                // object (already in its current state) replaces the reload.
                self.objects[existing] = object.clone();
            } else {
                self.objects.push(object.clone());
            }
        }
        if !edits.added_objects.is_empty()
            && let Some(order) = &edits.object_order
        {
            self.order_objects(order);
        }
        self.replay_printable_auto_drop(edits);
        for &((object_id, instance_id), label) in &edits.labels {
            let Some(object) = self
                .objects
                .iter_mut()
                .find(|object| object.id() == object_id)
            else {
                continue;
            };
            object
                .instances
                .iter_mut()
                .chain(&mut object.import_instances)
                .filter(|instance| instance.instance_id() == instance_id)
                .for_each(|instance| apply_label(instance, label));
        }
        if let Some((x, y)) = &edits.wipe_tower {
            let floats =
                |values: &[f64]| OrcaFloats(values.iter().copied().map(OrcaFloat).collect());
            let print = &mut self.settings.project.print;
            print.wipe_tower_x = floats(x);
            print.wipe_tower_y = floats(y);
            for (key, values) in [("wipe_tower_x", x), ("wipe_tower_y", y)] {
                let values = values
                    .iter()
                    .copied()
                    .map(crate::options::format_number)
                    .collect::<Vec<_>>();
                self.documents
                    .project_settings_raw
                    .insert_strings(key, &values);
            }
        }
        let Some(plates) = &edits.plates else {
            return;
        };
        let old_plates = std::mem::take(&mut self.plates);
        let documents = &mut self.documents;
        let old_settings = std::mem::take(&mut documents.model_settings.plates);
        let old_sequences = std::mem::replace(
            &mut documents.filament_sequences,
            FilamentSequences(Default::default()),
        );
        let mut new_plates = Vec::with_capacity(plates.len());
        for (index, plate) in plates.iter().enumerate() {
            let id = index as u32 + 1;
            let source = plate.source;
            let assembly_settings = source
                .and_then(|source| old_plates.get(source))
                .or_else(|| old_plates.get(index))
                .map(|old| old.assembly_settings.clone())
                .unwrap_or_default();
            new_plates.push(PlateMetadata::new_with_assembly_settings(
                id,
                plate.instances.clone(),
                assembly_settings,
            ));
            let mut settings = source
                .and_then(|source| old_settings.get(source).cloned())
                .unwrap_or(PlateSettings {
                    metadata: Vec::new(),
                    model_instances: Vec::new(),
                });
            // PartPlate.cpp:6792,8434: renumber surviving plates' plater_id after compaction.
            let id_text = id.to_string();
            if let Some(entry) = settings
                .metadata
                .iter_mut()
                .find(|item| item.key == "plater_id")
            {
                entry.value = id_text;
            } else {
                settings
                    .metadata
                    .push(crate::project::model_settings::Metadata {
                        key: "plater_id".to_owned(),
                        value: id_text,
                    });
            }
            if let Some(entry) = settings
                .metadata
                .iter_mut()
                .rfind(|item| item.key == "plater_name")
            {
                entry.value.clone_from(&plate.name);
            } else if !plate.name.is_empty() {
                settings
                    .metadata
                    .push(crate::project::model_settings::Metadata {
                        key: "plater_name".to_owned(),
                        value: plate.name.clone(),
                    });
            }
            if let Some(grouping) = &plate.grouping {
                grouping.apply(&mut settings.metadata);
            }
            if let Some(sequences) = &plate.sequences {
                sequences.apply(&mut settings.metadata);
            }
            crate::project::plate_config::write_plate_bed_type(
                &mut settings.metadata,
                plate.bed_type,
            );
            crate::project::plate_config::write_plate_print_sequence(
                &mut settings.metadata,
                plate.print_sequence,
            );
            crate::project::plate_config::write_plate_spiral_mode(
                &mut settings.metadata,
                plate.spiral_mode,
            );
            crate::project::plate_config::write_plate_imex_mode(
                &mut settings.metadata,
                plate.imex_mode.as_deref(),
            );
            crate::project::plate_config::write_plate_imex_head_filament_map(
                &mut settings.metadata,
                plate.imex_head_filament_map.as_deref(),
            );
            documents.model_settings.plates.push(settings);
            let Some(source) = source else {
                continue;
            };
            if let Some(sequence) = old_sequences.0.get(&PlateId::new(source as u32 + 1)) {
                documents
                    .filament_sequences
                    .0
                    .insert(PlateId::new(id), sequence.clone());
            }
        }
        self.plates = new_plates;
    }
}

impl Project {
    /// Replays the session's printable and auto-drop flags by id. The
    /// import copy is swapped back in by plate selection
    /// (`selected_import_objects`), so it takes the same flags
    /// (`set_instance_transform` syncs the copies the same way).
    fn replay_printable_auto_drop(&mut self, edits: &PlaterEdits) {
        for &((object_id, instance_id), printable) in &edits.printable {
            let Some(object) = self.objects.iter().position(|o| o.id() == object_id) else {
                continue;
            };
            let object = &mut self.objects[object];
            for instance in object
                .instances
                .iter_mut()
                .chain(&mut object.import_instances)
                .filter(|instance| instance.instance_id == instance_id)
            {
                instance.printable = printable;
            }
        }
        for (&object_id, &auto_drop) in &edits.auto_drop {
            let Some(object) = self.objects.iter().position(|o| o.id() == object_id) else {
                continue;
            };
            let object = &mut self.objects[object];
            for instance in object
                .instances
                .iter_mut()
                .chain(&mut object.import_instances)
            {
                instance.auto_drop = auto_drop;
            }
        }
    }

    /// Gives every object without a backup id the next free id in model order
    /// (`Model::get_object_backup_id`, `Model.cpp:747-760`).
    pub(crate) fn number_object_backups(&mut self) {
        let mut next = self
            .objects
            .iter()
            .filter_map(|object| object.backup_id)
            .max()
            .unwrap_or(0)
            + 1;
        for object in &mut self.objects {
            if object.backup_id.is_none() {
                object.backup_id = Some(next);
                next += 1;
            }
        }
    }

    /// Puts the objects in the order of their ids in `order`.
    pub(crate) fn order_objects(&mut self, order: &[u32]) {
        self.objects
            .sort_by_key(|object| order.iter().position(|id| *id == object.id()));
    }

    pub(crate) fn clear_object_backup_ids(&mut self) {
        for object in &mut self.objects {
            object.backup_id = None;
        }
    }

    pub(crate) fn retain_objects(&mut self, ids: &std::collections::BTreeSet<u32>) {
        self.objects.retain(|object| ids.contains(&object.id()));
    }
}

fn apply_label(instance: &mut crate::ProjectInstance, label: u32) {
    if instance.identify_id() != label {
        instance.set_unique_label(label);
    }
}

/// `c` with `loaded · T(c) = imported`: `A·c = t_imported - t_loaded` for the shared linear part
/// `A`, solved by Cramer's rule.
pub(super) fn object_offset(
    loaded: crate::Transform3d,
    imported: crate::Transform3d,
) -> crate::Point3d {
    let (m, t) = (loaded.as_matrix(), imported.as_matrix());
    let b = [0, 1, 2].map(|row| t[row][3] - m[row][3]);
    let determinant = loaded.linear_determinant();
    let solve = |column: usize| {
        let mut replaced = *m;
        for row in 0..3 {
            replaced[row][column] = b[row];
        }
        crate::Transform3d::from_rows(replaced).linear_determinant() / determinant
    };
    crate::Point3d::new(solve(0), solve(1), solve(2))
}
