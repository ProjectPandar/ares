use std::collections::BTreeSet;

use super::{Model, PlaterSession};
use crate::plater::selection;
use crate::{SliceError, plater::auto_orient_instance};

impl PlaterSession {
    /// Auto-orients selected objects, every object on unlocked plates, or the current plate.
    /// `selected_object` is the object selected by `Q`; `current_plate` is the `Shift+Q` scope.
    pub fn auto_orient(
        &mut self,
        selected_object: Option<usize>,
        current_plate: Option<usize>,
    ) -> Result<(), SliceError> {
        let keys = self.orientation_targets(selected_object, current_plate)?;
        for (object, instance) in keys {
            if self.project.objects()[object]
                .instances()
                .get(instance)
                .is_none()
            {
                continue;
            }
            let key = (object, instance);
            let min_z_before = selection::instance_bounding_box(&self.project, key).0[2];
            let object_id = self.project.objects()[object].id();
            let instance_id = self.project.objects()[object].instances()[instance].instance_id();
            auto_orient_instance(&mut self.project, object_id, instance_id)?;
            self.plates
                .notify_instance_update(&Model(&mut self.project), key);
            if selection::drop_after_transform(&mut self.project, key, min_z_before) {
                self.plates
                    .notify_instance_update(&Model(&mut self.project), key);
            }
        }
        Ok(())
    }

    fn orientation_targets(
        &self,
        selected_object: Option<usize>,
        current_plate: Option<usize>,
    ) -> Result<BTreeSet<(usize, usize)>, SliceError> {
        let mut keys = BTreeSet::new();
        if let Some(plate) = current_plate {
            let Some(target) = self.plates.plates.get(plate) else {
                return Err(SliceError::InvalidInput(format!(
                    "there is no plate {plate}"
                )));
            };
            if !target.instances.is_empty() && target.locked {
                return Err(SliceError::InvalidInput(
                    "This plate is locked.\nCannot auto-orient on this plate.".to_owned(),
                ));
            }
            keys.extend(target.instances.iter().copied());
            return Ok(keys);
        }

        let mut selected_is_locked = false;
        let instances = self
            .project
            .objects()
            .iter()
            .enumerate()
            .filter(|(object, _)| selected_object.is_none_or(|selected| selected == *object))
            .flat_map(|(object, item)| {
                (0..item.instances().len()).map(move |instance| (object, instance))
            });
        for key in instances {
            let Some(plate) = self
                .plates
                .plates
                .iter()
                .find(|plate| plate.instances.contains(&key))
            else {
                continue;
            };
            if plate.locked {
                selected_is_locked |= selected_object.is_some();
            } else {
                keys.insert(key);
            }
        }
        if selected_object.is_some() && keys.is_empty() && selected_is_locked {
            return Err(SliceError::InvalidInput(
                "All the selected objects are on a locked plate.\nCannot auto-orient these objects."
                    .to_owned(),
            ));
        }
        Ok(keys)
    }
}
