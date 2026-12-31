//! The object menu's "Delete" of a whole object (`Plater::priv::delete_object_from_model`,
//! `Plater.cpp:10750-10791` at v2.5.0-beta `345efec64`). See
//! `docs/architecture/web-plater-delete-object.md`.

use super::PlaterSession;
use crate::{ProjectVolumeType, SliceError};

/// `ObjectList::del_subobject_from_object` refusal values (`GUI_ObjectList.cpp:3056-3067`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DeleteVolumeOutcome {
    Deleted,
    LastSolidPart,
    PartOfCut {
        connector: bool,
        solid: bool,
        negative: bool,
    },
}

#[derive(Clone, Copy)]
enum SelectionAction {
    Object(usize),
    Instance(usize, usize),
    Volume(usize, usize),
}

fn push_action(actions: &mut Vec<(usize, usize, SelectionAction)>, action: SelectionAction) {
    let (object, sub) = match action {
        SelectionAction::Object(object) => (object, 0),
        SelectionAction::Instance(object, instance) => (object, instance),
        SelectionAction::Volume(object, volume) => (object, volume),
    };
    actions.push((object, sub, action));
}

fn single_object_actions(
    object: usize,
    instances: &std::collections::BTreeMap<usize, std::collections::BTreeSet<usize>>,
    item: &crate::ProjectObject,
    total_selected: usize,
    actions: &mut Vec<(usize, usize, SelectionAction)>,
) {
    let volumes_count = item.volumes().len();
    let instances_count = item.instances().len();
    if total_selected == volumes_count * instances_count {
        push_action(actions, SelectionAction::Object(object));
        return;
    }
    if instances.len() == 1 {
        let (&instance, volumes) = instances.iter().next().unwrap();
        if volumes.len() == volumes_count {
            push_action(actions, SelectionAction::Instance(object, instance));
            return;
        }
        let modifiers = volumes
            .iter()
            .filter(|&&volume| {
                item.volumes()[volume].volume_type() != crate::ProjectVolumeType::ModelPart
            })
            .count();
        if modifiers > 0 && modifiers < volumes.len() && instances_count > 1 {
            push_action(actions, SelectionAction::Instance(object, instance));
            return;
        }
        for &volume in volumes {
            push_action(actions, SelectionAction::Volume(object, volume));
        }
        return;
    }
    if instances.len() * volumes_count == total_selected || instances.len() != instances_count {
        for &instance in instances.keys() {
            push_action(actions, SelectionAction::Instance(object, instance));
        }
        return;
    }
    push_action(actions, SelectionAction::Object(object));
}

fn mixed_object_actions(
    project: &crate::Project,
    object: usize,
    instances: &std::collections::BTreeMap<usize, std::collections::BTreeSet<usize>>,
    actions: &mut Vec<(usize, usize, SelectionAction)>,
) {
    let item = &project.objects()[object];
    if item.instances().len() == 1 {
        let volumes = instances.values().next().unwrap();
        if volumes.len() == item.volumes().len() {
            push_action(actions, SelectionAction::Object(object));
            return;
        }
        for &volume in volumes {
            push_action(actions, SelectionAction::Volume(object, volume));
        }
        return;
    }
    if instances.len() == item.instances().len() {
        push_action(actions, SelectionAction::Object(object));
        return;
    }
    for &instance in instances.keys() {
        push_action(actions, SelectionAction::Instance(object, instance));
    }
}

fn multiple_object_actions(
    project: &crate::Project,
    groups: &std::collections::BTreeMap<
        usize,
        std::collections::BTreeMap<usize, std::collections::BTreeSet<usize>>,
    >,
    actions: &mut Vec<(usize, usize, SelectionAction)>,
) {
    let all_complete = groups.iter().all(|(&object, instances)| {
        let item = &project.objects()[object];
        instances.len() == item.instances().len()
            && instances
                .values()
                .all(|volumes| volumes.len() == item.volumes().len())
    });
    if all_complete {
        for &object in groups.keys() {
            push_action(actions, SelectionAction::Object(object));
        }
        return;
    }
    for (&object, instances) in groups {
        mixed_object_actions(project, object, instances, actions);
    }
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

    /// Canvas/Delete key (`Selection::erase`, `Selection.cpp:1893-2005` and
    /// `update_type` `:2317-2450`) over `(object, instance, volume)` triples.
    /// One function for all callers; one refusal ends the loop and stays applied results.
    pub fn delete_selection(
        &mut self,
        selection: &[(usize, usize, usize)],
    ) -> Result<DeleteVolumeOutcome, SliceError> {
        if selection.is_empty() {
            return Err(SliceError::InvalidInput("no objects selected".to_owned()));
        }
        let mut unique = std::collections::BTreeSet::new();
        for &(object, instance, volume) in selection {
            let item =
                self.project.objects().get(object).ok_or_else(|| {
                    SliceError::InvalidInput(format!("there is no object {object}"))
                })?;
            if instance >= item.instances().len() {
                return Err(SliceError::InvalidInput(format!(
                    "no instance {instance} of object {object}"
                )));
            }
            if volume >= item.volumes().len() {
                return Err(SliceError::InvalidInput(format!(
                    "no volume {volume} of object {object}"
                )));
            }
            unique.insert((object, instance, volume));
        }
        let mut groups = std::collections::BTreeMap::<
            usize,
            std::collections::BTreeMap<usize, std::collections::BTreeSet<usize>>,
        >::new();
        for (object, instance, volume) in unique {
            groups
                .entry(object)
                .or_default()
                .entry(instance)
                .or_default()
                .insert(volume);
        }
        let mut actions: Vec<(usize, usize, SelectionAction)> = Vec::new();
        let total_selected: usize = groups
            .values()
            .flat_map(|instances| instances.values())
            .map(|volumes| volumes.len())
            .sum();
        if groups.len() == 1 {
            let (&object, instances) = groups.iter().next().unwrap();
            single_object_actions(
                object,
                instances,
                &self.project.objects()[object],
                total_selected,
                &mut actions,
            );
        } else {
            multiple_object_actions(&self.project, &groups, &mut actions);
        }
        actions.sort_by_key(|&(object, sub, _)| (object, sub));
        for (_, _, action) in actions.into_iter().rev() {
            let outcome = match action {
                SelectionAction::Object(object) => {
                    self.delete_object(object)?;
                    DeleteVolumeOutcome::Deleted
                }
                SelectionAction::Instance(object, instance) => {
                    self.delete_instance(object, instance)?;
                    DeleteVolumeOutcome::Deleted
                }
                SelectionAction::Volume(object, volume) => self.delete_volume(object, volume)?,
            };
            if outcome != DeleteVolumeOutcome::Deleted {
                return Ok(outcome);
            }
        }
        Ok(DeleteVolumeOutcome::Deleted)
    }

    /// List rows (`ObjectList::remove`, `GUI_ObjectList.cpp:4713-4766`): rows carry volume
    /// ids; a row whose part disappeared after the last volume got a new id is skipped
    /// silently. Returns only refusals, in row order.
    pub fn delete_volume_rows(
        &mut self,
        object: usize,
        volume_ids: &[u32],
    ) -> Result<Vec<DeleteVolumeOutcome>, SliceError> {
        let mut refusals = Vec::new();
        for &id in volume_ids {
            let Some(index) = self
                .project
                .objects()
                .get(object)
                .and_then(|item| item.volumes().iter().position(|volume| volume.id() == id))
            else {
                continue;
            };
            let outcome = self.delete_volume(object, index)?;
            if outcome != DeleteVolumeOutcome::Deleted {
                refusals.push(outcome);
            }
        }
        Ok(refusals)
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
