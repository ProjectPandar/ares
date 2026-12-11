//! The object menu's "Center" (`Plater::center_selection`,
//! `Plater.cpp:10931-10934` → `Selection::center`, `Selection.cpp:539-552`).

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
        let (mut min, mut max) = selection::instance_bounding_box(&self.project, (object, 0));
        for instance in 1..instances {
            let (other_min, other_max) =
                selection::instance_bounding_box(&self.project, (object, instance));
            for axis in 0..3 {
                min[axis] = min[axis].min(other_min[axis]);
                max[axis] = max[axis].max(other_max[axis]);
            }
        }
        if min.iter().zip(&max).any(|(lo, hi)| lo > hi) {
            return Err(SliceError::InvalidInput(format!(
                "object {object} has no model-part volume"
            )));
        }
        let target = self.plates.center_origin(plate);
        let displacement = [
            target[0] - 0.5 * (min[0] + max[0]),
            target[1] - 0.5 * (min[1] + max[1]),
        ];
        if displacement == [0.0, 0.0] {
            return Ok(());
        }
        for instance in 0..instances {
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
