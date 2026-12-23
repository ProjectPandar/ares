//! Moves and rotations of the selected copies (`Selection`, then the canvas step that writes them
//! to the model). See `docs/architecture/2026-12-23-plater-instance-sync.md`.

use std::collections::BTreeSet;

use super::{Model, PlaterSession};
use crate::SliceError;
use crate::plater::plate_list::InstanceKey;
use crate::plater::{lay_on_face_instance, selection};

impl PlaterSession {
    /// A move by `displacement` in world coordinates: `Selection::translate`
    /// then `GLCanvas3D::do_move` (`GLCanvas3D.cpp:5681-5790`).
    pub fn translate_instance(
        &mut self,
        object: usize,
        instance: usize,
        displacement: [f64; 3],
    ) -> Result<(), SliceError> {
        self.translate_instances(&[(object, instance)], displacement)
    }

    /// [`translate_instance`](Self::translate_instance) for several selected
    /// `(object, instance)` pairs.
    pub fn translate_instances(
        &mut self,
        instances: &[(usize, usize)],
        displacement: [f64; 3],
    ) -> Result<(), SliceError> {
        let selected = self.selected(instances)?;
        selection::translate_selection(&mut self.project, &selected, displacement);
        for key in selected {
            self.plates
                .notify_instance_update(&Model(&mut self.project), key);
            if selection::drop_after_move(&mut self.project, key) {
                self.plates
                    .notify_instance_update(&Model(&mut self.project), key);
            }
        }
        Ok(())
    }

    /// A rotation by `rotation` (radians, `Geometry::rotation_transform` order)
    /// about the world axes: `Selection::rotate` then `GLCanvas3D::do_rotate`
    /// (`GLCanvas3D.cpp:5819-5905`). The gizmo rings and the relative rotation
    /// fields both rotate this way.
    pub fn rotate_instance(
        &mut self,
        object: usize,
        instance: usize,
        rotation: [f64; 3],
    ) -> Result<(), SliceError> {
        self.rotate_instances(&[(object, instance)], rotation)
    }

    /// [`rotate_instance`](Self::rotate_instance) for several selected
    /// `(object, instance)` pairs, about their common centre.
    pub fn rotate_instances(
        &mut self,
        instances: &[(usize, usize)],
        rotation: [f64; 3],
    ) -> Result<(), SliceError> {
        let selected = self.selected(instances)?;
        let min_zs: Vec<f64> = selected
            .iter()
            .map(|&key| selection::instance_bounding_box(&self.project, key).0[2])
            .collect();
        selection::rotate(&mut self.project, &selected, rotation);
        for (key, min_z) in selected.into_iter().zip(min_zs) {
            self.plates
                .notify_instance_update(&Model(&mut self.project), key);
            if selection::drop_after_transform(&mut self.project, key, min_z) {
                self.plates
                    .notify_instance_update(&Model(&mut self.project), key);
            }
        }
        Ok(())
    }

    pub fn lay_on_face(
        &mut self,
        object: usize,
        instance: usize,
        normal: [f64; 3],
    ) -> Result<(), SliceError> {
        self.check(object, instance)?;
        let key = (object, instance);
        lay_on_face_instance(&mut self.project, object, instance, normal);
        self.plates
            .notify_instance_update(&Model(&mut self.project), key);
        Ok(())
    }

    fn selected(&self, instances: &[(usize, usize)]) -> Result<BTreeSet<InstanceKey>, SliceError> {
        instances
            .iter()
            .map(|&(object, instance)| {
                self.check(object, instance)?;
                Ok((object, instance))
            })
            .collect()
    }
}
