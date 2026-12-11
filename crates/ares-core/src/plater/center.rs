//! The object menu's "Center" (`Plater::center_selection`,
//! `Plater.cpp:10931-10934` → `Selection::center`, `Selection.cpp:539-552`)
//! for one object and for a multi-object selection
//! (`MenuFactory::multi_selection_menu`, `GUI_Factories.cpp:2224`).

use super::PlaterSession;
use super::selection;
use crate::{Point3d, SliceError};

impl PlaterSession {
    /// Centers one object on its own plate: every instance shifts by
    /// `plate_center - bbox_center` in XY, z unchanged. Already centred is a
    /// no-op (the menu enable predicate, `GUI_Factories.cpp:2411-2418`).
    pub fn center_object(&mut self, object: usize) -> Result<(), SliceError> {
        let instances = self
            .project
            .objects()
            .get(object)
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?
            .instances()
            .len();
        if instances == 0 {
            return Err(SliceError::InvalidInput(format!(
                "object {object} has no instances"
            )));
        }
        let Some(plate) = self
            .plates
            .plates
            .iter()
            .position(|plate| (0..instances).any(|i| plate.instances.contains(&(object, i))))
        else {
            return Err(SliceError::InvalidInput(format!(
                "object {object} is not on a plate"
            )));
        };
        let instances: Vec<(usize, usize)> = (0..instances).map(|i| (object, i)).collect();
        // Past the plate lookup the only failure left is the empty-bbox one,
        // which keeps this operation's original message.
        self.center_on_plate(&instances, plate).map_err(|_| {
            SliceError::InvalidInput(format!("object {object} has no model-part volume"))
        })
    }

    /// Centers a multi-object selection on its plate: the union bounding box
    /// of every selected instance shifts by the one shared displacement
    /// `plate_center - union_center` in XY, z unchanged, preserving the
    /// objects' relative placement (`Selection::center`,
    /// `Selection.cpp:539-552` — selected plate at `:541`, distance at
    /// `:544-548` — over the `get_bounding_box` union at
    /// `Selection.cpp:994-1006`, applied to every fully selected instance by
    /// `move_to_center`, `Selection.cpp:1246-1277`, and written back per
    /// instance by `ModelObject::translate_instance`, `Model.cpp:1929-1935`).
    /// Already centred is a no-op (the menu enable predicate,
    /// `GUI_Factories.cpp:2411-2418`). The selection is deduplicated like the
    /// GUI's selection cache, and every selected instance must sit on the
    /// one (selected) plate; cross-plate selections are deferred.
    pub fn center_objects(&mut self, objects: &[usize]) -> Result<(), SliceError> {
        let instances = self.selected_instances(objects)?;
        let plate = self.selection_plate(&instances)?;
        self.center_on_plate(&instances, plate)
    }

    /// A whole-object selection as instance keys: duplicates collapse,
    /// every listed object must exist and have instances (the GUI's
    /// instance-mode selection cache behind both Center and Align).
    pub(super) fn selected_instances(
        &self,
        objects: &[usize],
    ) -> Result<Vec<(usize, usize)>, SliceError> {
        if objects.is_empty() {
            return Err(SliceError::InvalidInput("no objects selected".to_string()));
        }
        let mut selected: Vec<usize> = Vec::new();
        for &object in objects {
            if !selected.contains(&object) {
                selected.push(object);
            }
        }
        let mut instances: Vec<(usize, usize)> = Vec::new();
        for &object in &selected {
            let count = self
                .project
                .objects()
                .get(object)
                .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))?
                .instances()
                .len();
            if count == 0 {
                return Err(SliceError::InvalidInput(format!(
                    "object {object} has no instances"
                )));
            }
            instances.extend((0..count).map(|i| (object, i)));
        }
        Ok(instances)
    }

    /// The one plate holding every selected instance; a selection split
    /// across plates (or off every plate) is rejected.
    pub(super) fn selection_plate(
        &self,
        instances: &[(usize, usize)],
    ) -> Result<usize, SliceError> {
        let Some(plate) = self.plate_of_instance(instances[0]) else {
            return Err(SliceError::InvalidInput(
                "selected objects are not on a plate".to_string(),
            ));
        };
        if instances
            .iter()
            .any(|&instance| self.plate_of_instance(instance).is_none())
        {
            return Err(SliceError::InvalidInput(
                "selected objects are not on a plate".to_string(),
            ));
        }
        if instances
            .iter()
            .any(|&instance| self.plate_of_instance(instance) != Some(plate))
        {
            return Err(SliceError::InvalidInput(
                "selected objects are not on the same plate".to_string(),
            ));
        }
        Ok(plate)
    }

    fn plate_of_instance(&self, instance: (usize, usize)) -> Option<usize> {
        self.plates
            .plates
            .iter()
            .position(|plate| plate.instances.contains(&instance))
    }

    /// The shared `Selection::center` displacement for one plate's instance
    /// set: union the instance bounding boxes, shift every instance by
    /// `plate_center - union_center` in XY.
    fn center_on_plate(
        &mut self,
        instances: &[(usize, usize)],
        plate: usize,
    ) -> Result<(), SliceError> {
        let (mut min, mut max) = selection::instance_bounding_box(&self.project, instances[0]);
        for &instance in &instances[1..] {
            let (other_min, other_max) = selection::instance_bounding_box(&self.project, instance);
            for axis in 0..3 {
                min[axis] = min[axis].min(other_min[axis]);
                max[axis] = max[axis].max(other_max[axis]);
            }
        }
        if min.iter().zip(&max).any(|(lo, hi)| lo > hi) {
            return Err(SliceError::InvalidInput(
                "selected objects have no model-part volume".to_string(),
            ));
        }
        let target = self.plates.center_origin(plate);
        let displacement = [
            target[0] - 0.5 * (min[0] + max[0]),
            target[1] - 0.5 * (min[1] + max[1]),
        ];
        if displacement == [0.0, 0.0] {
            return Ok(());
        }
        for &(object, instance) in instances {
            let transform = self.project.objects()[object].instances()[instance].transform();
            self.project.set_instance_transform(
                object,
                instance,
                transform.pretranslated(Point3d::new(displacement[0], displacement[1], 0.0)),
            );
        }
        Ok(())
    }
}
