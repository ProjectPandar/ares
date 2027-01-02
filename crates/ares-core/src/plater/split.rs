//! Plater session actions for Native split to objects and split to parts.

use super::PlaterSession;
use super::selection;
use crate::SliceError;

impl PlaterSession {
    /// Replaces one object with one object per model part or disconnected shell.
    /// `keep_z` is the Yes answer to `Plater::priv::split_object`'s floating
    /// Auto-Drop question: it disables Auto Drop on every result and keeps Z.
    pub fn split_to_objects(&mut self, object: usize, keep_z: bool) -> Result<(), SliceError> {
        self.split_to_objects_with_painting(object, keep_z, false)
    }

    /// `Plater::priv::split_object` with the app-config `keep_painting` value.
    pub fn split_to_objects_with_painting(
        &mut self,
        object: usize,
        keep_z: bool,
        keep_painting: bool,
    ) -> Result<(), SliceError> {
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
        let preview = self.split_preview.take();
        let replacements = self
            .project
            .split_object(object, preview.as_ref(), keep_painting)?;
        let first = self.project.objects().len() - replacements.len();
        self.project.settle_split_objects(first, keep_z);
        self.plates.notify_object_removed(object);
        for result in 0..replacements.len() {
            self.notify_instance_update((first + result, 0), true)?;
        }
        for (index, members) in memberships.into_iter().enumerate() {
            if members.is_empty() {
                continue;
            }
            for result in 0..replacements.len() {
                self.plates.plates[index].instances.extend(
                    members
                        .iter()
                        .copied()
                        .filter(|&instance| instance != 0)
                        .map(|instance| (first + result, instance)),
                );
            }
        }
        for result in 0..replacements.len() {
            self.plates.unprintable.instances.extend(
                unprintable
                    .iter()
                    .copied()
                    .filter(|&instance| instance != 0)
                    .map(|instance| (first + result, instance)),
            );
        }
        Ok(())
    }

    /// `Plater::priv::split_object` prompt condition (`Plater.cpp:11013-11021`):
    /// true when the object's Auto Drop is on and any split result instance 0
    /// has `get_instance_min_z(0) >= SINKING_MIN_Z_THRESHOLD` (0.05).
    pub fn would_split_leave_floating_parts(&mut self, object: usize) -> Result<bool, SliceError> {
        let source = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?;
        if !source
            .instances()
            .iter()
            .all(crate::ProjectInstance::auto_drop)
        {
            self.split_preview = None;
            return Ok(false);
        }
        let (floating, preview) = self
            .project
            .split_preview(object, selection::SINKING_MIN_Z_THRESHOLD)?;
        self.split_preview = Some(preview);
        Ok(floating)
    }

    /// Appends each disconnected shell in a volume to its owning object.
    pub fn split_to_parts(&mut self, object: usize, volume: usize) -> Result<(), SliceError> {
        self.split_to_parts_with_painting(object, volume, false)
    }

    /// `ModelVolume::split` with the app-config `keep_painting` value.
    pub fn split_to_parts_with_painting(
        &mut self,
        object: usize,
        volume: usize,
        keep_painting: bool,
    ) -> Result<(), SliceError> {
        self.project.split_volume(object, volume, keep_painting)?;
        let id = self.project.objects()[object].id();
        if !self.split_objects.contains(&id) {
            self.split_objects.push(id);
        }
        Ok(())
    }
}
