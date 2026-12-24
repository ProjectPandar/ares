//! Plater session actions for Native split to objects and split to parts.

use super::PlaterSession;
use crate::SliceError;

impl PlaterSession {
    /// Replaces one object with one object per model part or disconnected shell.
    pub fn split_to_objects(&mut self, object: usize) -> Result<(), SliceError> {
        self.project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        let memberships = self
            .plates
            .plates
            .iter()
            .map(|plate| {
                plate
                    .instances
                    .iter()
                    .filter_map(|&(item, instance)| (item == object).then_some(instance))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let unprintable = self
            .plates
            .unprintable
            .instances
            .iter()
            .filter_map(|&(item, instance)| (item == object).then_some(instance))
            .collect::<Vec<_>>();
        let replacements = self.project.split_object(object)?;
        let first = self.project.objects().len() - replacements.len();
        self.project.ensure_import_objects_on_bed();
        self.plates.notify_object_removed(object);
        for result in 0..replacements.len() {
            self.notify_instance_update((first + result, 0), true);
        }
        for (index, members) in memberships.into_iter().enumerate() {
            if members.is_empty() {
                continue;
            }
            for result in 0..replacements.len() {
                self.plates.plates[index]
                    .instances
                    .extend(members.iter().map(|&instance| (first + result, instance)));
            }
        }
        for result in 0..replacements.len() {
            self.plates.unprintable.instances.extend(
                unprintable
                    .iter()
                    .map(|&instance| (first + result, instance)),
            );
        }
        Ok(())
    }

    /// Appends each disconnected shell in a volume to its owning object.
    pub fn split_to_parts(&mut self, object: usize, volume: usize) -> Result<(), SliceError> {
        self.project.split_volume(object, volume)?;
        let id = self.project.objects()[object].id();
        if !self.split_objects.contains(&id) {
            self.split_objects.push(id);
        }
        Ok(())
    }
}
