//! Plater session actions for Native split to objects and split to parts.

use super::PlaterSession;
use crate::SliceError;

impl PlaterSession {
    /// Replaces one single-instance object with its disconnected model components.
    pub fn split_to_objects(&mut self, object: usize) -> Result<(), SliceError> {
        let source = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        let instance_count = source.instances().len();
        if instance_count != 1 {
            return Err(SliceError::InvalidInput(
                "split requires an object with one instance".to_owned(),
            ));
        }
        let memberships = self
            .plates
            .plates
            .iter()
            .map(|plate| plate.instances.contains(&(object, 0)))
            .collect::<Vec<_>>();
        let unprintable = self.plates.unprintable.instances.contains(&(object, 0));
        let replacements = self.project.split_object(object)?;
        self.project.ensure_import_objects_on_bed();
        self.plates.notify_object_removed(object);
        for (index, assigned) in memberships.into_iter().enumerate() {
            if !assigned {
                continue;
            }
            for result in 0..replacements.len() {
                self.plates.plates[index]
                    .instances
                    .insert((object + result, 0));
            }
        }
        if unprintable {
            for result in 0..replacements.len() {
                self.plates
                    .unprintable
                    .instances
                    .insert((object + result, 0));
            }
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
