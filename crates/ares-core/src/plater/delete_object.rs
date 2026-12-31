//! The object menu's "Delete" of a whole object (`Plater::priv::delete_object_from_model`,
//! `Plater.cpp:10750-10791` at v2.5.0-beta `345efec64`). See
//! `docs/architecture/web-plater-delete-object.md`.

use super::PlaterSession;
use crate::{ProjectVolumeType, SliceError};

/// `ObjectList::del_subobject_from_object` refusal values (`GUI_ObjectList.cpp:3056-3067`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeleteVolumeOutcome {
    Deleted,
    LastSolidPart,
    PartOfCut {
        connector: bool,
        solid: bool,
        negative: bool,
    },
}

impl PlaterSession {
    /// `delete_object_from_model(object)`: `Model::delete_object`, then
    /// `notify_instance_removed(object, -1)`. The cut-object warning cannot apply: no session object
    /// is cut. `InvalidInput` for no such object.
    pub fn delete_object(&mut self, object: usize) -> Result<(), SliceError> {
        let id = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?
            .id();
        self.project.delete_object(object);
        self.plates.notify_object_removed(object);
        self.arrange_orders
            .retain(|&(object_id, _), _| object_id != id);
        Ok(())
    }

    /// Deletes ONE volume: `ObjectList::del_subobject_from_object` (`GUI_ObjectList.cpp:3037-3095`).
    /// Refusals return the outcome value in source order: last solid part first, then a
    /// solid/negative volume of a cut object.
    pub fn delete_volume(
        &mut self,
        object: usize,
        volume: usize,
    ) -> Result<DeleteVolumeOutcome, SliceError> {
        let item = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        let target = item
            .volumes()
            .get(volume)
            .ok_or_else(|| SliceError::InvalidInput("there is no volume to delete".to_owned()))?;
        let kind = target.volume_type();
        let solid_count = item
            .volumes()
            .iter()
            .filter(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
            .count();
        if kind == ProjectVolumeType::ModelPart && solid_count == 1 {
            return Ok(DeleteVolumeOutcome::LastSolidPart);
        }
        if item.is_cut()
            && matches!(
                kind,
                ProjectVolumeType::ModelPart | ProjectVolumeType::NegativeVolume
            )
        {
            return Ok(DeleteVolumeOutcome::PartOfCut {
                connector: target.is_cut_connector(),
                solid: kind == ProjectVolumeType::ModelPart,
                negative: kind == ProjectVolumeType::NegativeVolume,
            });
        }
        self.project.delete_volume(object, volume)?;
        for instance in 0..self.project.objects()[object].instances().len() {
            self.notify_instance_update((object, instance), false);
        }
        Ok(DeleteVolumeOutcome::Deleted)
    }

    /// Canvas/Delete key (`Selection::erase`, `Selection.cpp:1893-1996`): all parts of an
    /// object selected delete the object; parts of several objects go in reversed
    /// `(object, volume)` order; the first refusal ends the loop and deletions before it stay.
    pub fn delete_selected_volumes(
        &mut self,
        selection: &[(usize, usize)],
    ) -> Result<DeleteVolumeOutcome, SliceError> {
        let unique: std::collections::BTreeSet<(usize, usize)> =
            selection.iter().copied().collect();
        let mut full_objects = if let Some(&(object, _)) = unique.first()
            && unique.iter().all(|&(owner, _)| owner == object)
            && self.project.objects().get(object).is_some_and(|item| {
                item.volumes().len() == unique.len()
                    && unique
                        .iter()
                        .enumerate()
                        .all(|(expected, &(_, volume))| volume == expected)
            }) {
            std::collections::BTreeSet::from([object])
        } else {
            std::collections::BTreeSet::new()
        };
        let mut deleted_objects = std::collections::BTreeSet::new();
        for (object, volume) in unique.into_iter().rev() {
            if deleted_objects.contains(&object) {
                continue;
            }
            if full_objects.remove(&object) {
                self.delete_object(object)?;
                deleted_objects.insert(object);
                continue;
            }
            let outcome = self.delete_volume(object, volume)?;
            if outcome != DeleteVolumeOutcome::Deleted {
                return Ok(outcome);
            }
        }
        Ok(DeleteVolumeOutcome::Deleted)
    }

    /// List rows (`ObjectList::remove`, `GUI_ObjectList.cpp:4490-4572`): row order; a refused
    /// row is skipped and later rows still run.
    pub fn delete_volume_rows(
        &mut self,
        rows: &[(usize, usize)],
    ) -> Result<Vec<DeleteVolumeOutcome>, SliceError> {
        let mut outcomes = Vec::with_capacity(rows.len());
        for &(object, volume) in rows {
            outcomes.push(self.delete_volume(object, volume)?);
        }
        Ok(outcomes)
    }

    /// The plate menu's "Delete All" (`Selection::remove_curr_plate`, `Selection.cpp:507-525` at
    /// v2.5.0-beta `345efec64`; see `docs/architecture/web-plater-plate-delete-all.md`) on the
    /// current plate.
    pub fn delete_plate_objects(&mut self) -> Result<(), SliceError> {
        // `get_volume_idxs_from_plate` (`Selection.cpp:2256`): every instance the plate contains
        // or overlaps, whole.
        let mut selected = std::collections::BTreeMap::<usize, Vec<usize>>::new();
        for key in super::session::keys(&self.project) {
            let bbox = super::selection::instance_bounding_box(&self.project, key);
            if self.plates.holds_or_reaches(self.current_plate, key, &bbox) {
                selected.entry(key.0).or_default().push(key.1);
            }
        }
        // `erase()` (`:1893-1996`): an object with every instance selected goes whole, else its
        // selected instances go; `delete_from_model_and_list` walks the items from the highest
        // object and instance index down (`GUI_ObjectList.hpp:86-91`, `.cpp:4490-4558`).
        for (object, instances) in selected.into_iter().rev() {
            if instances.len() == self.project.objects()[object].instances().len() {
                self.delete_object(object)?;
            } else {
                instances
                    .into_iter()
                    .rev()
                    .try_for_each(|instance| self.delete_instance(object, instance))?;
            }
        }
        Ok(())
    }

    /// The Edit menu's "Delete All" (`Plater::priv::delete_all_objects_from_model`,
    /// `Plater.cpp:10793-10821`; see `docs/architecture/web-plater-delete-all.md`). `InvalidInput`
    /// without objects, where `MainFrame::can_delete_all` (`MainFrame.cpp:2128-2131`) is false.
    pub fn delete_all_objects(&mut self) -> Result<(), SliceError> {
        if self.project.objects().is_empty() {
            return Err(SliceError::InvalidInput(
                "there is no object to delete".to_owned(),
            ));
        }
        self.plates.clear();
        self.project.delete_all_objects();
        self.arrange_orders.clear();
        Ok(())
    }

    /// "Delete" with one instance selected (`Plater::remove_selected` → `Selection::erase`,
    /// `Selection.cpp:1893-1996` at v2.5.0-beta `345efec64`; see
    /// `docs/architecture/web-plater-delete-instance.md`). `InvalidInput` for no such instance.
    pub fn delete_instance(&mut self, object: usize, instance: usize) -> Result<(), SliceError> {
        self.check(object, instance)?;
        let item = &self.project.objects()[object];
        // A lone instance is `is_single_full_object`: the object goes (`Selection.cpp:1898-1899`).
        if item.instances().len() == 1 {
            return self.delete_object(object);
        }
        // `del_subobject_from_object` (`GUI_ObjectList.cpp:3065, 3070`): `delete_instance` and
        // `changed_object`. No plate is notified: every plate keeps its pairs, and the last
        // one now names no instance.
        let id = (item.id(), item.instances()[instance].instance_id());
        self.project.delete_instance(object, instance);
        self.arrange_orders.remove(&id);
        Ok(())
    }

    /// The loaded objects `delete_object` removed, by id.
    pub(super) fn deleted_objects(&self) -> Vec<u32> {
        self.loaded_instances
            .keys()
            .copied()
            .filter(|id| {
                !self
                    .project
                    .objects()
                    .iter()
                    .any(|object| object.id() == *id)
            })
            .collect()
    }
}
