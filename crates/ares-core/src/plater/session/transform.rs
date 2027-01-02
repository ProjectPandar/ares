//! Moves and rotations of the selected copies (`Selection`, then the canvas step that writes them
//! to the model). See `docs/architecture/2026-12-23-plater-instance-sync.md`.

use std::collections::BTreeSet;

use super::{PlaterSession, keys};
use crate::SliceError;
use crate::plater::CoordinateType;
use crate::plater::flatten_instance;
use crate::plater::plate_list::InstanceKey;
use crate::plater::selection::{self, SelectionMode, SelectionOperation, SyncRotationType};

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
        self.translate_instances_in(instances, displacement, CoordinateType::World)
    }

    /// A move by `displacement` in `coordinates`.
    pub fn translate_instance_in(
        &mut self,
        object: usize,
        instance: usize,
        displacement: [f64; 3],
        coordinates: CoordinateType,
    ) -> Result<(), SliceError> {
        self.translate_instances_in(&[(object, instance)], displacement, coordinates)
    }

    /// [`translate_instances`](Self::translate_instances) in `coordinates`.
    pub(in crate::plater) fn translate_instances_in(
        &mut self,
        instances: &[(usize, usize)],
        displacement: [f64; 3],
        coordinates: CoordinateType,
    ) -> Result<(), SliceError> {
        let selected = self.selected(instances)?;
        let keys = selection::selection_keys_of_instances(
            &self.project,
            &selected.iter().copied().collect::<Vec<_>>(),
        );
        self.transform_selection(
            SelectionMode::Instance,
            &keys,
            SelectionOperation::Translate {
                displacement,
                coordinates,
            },
        )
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
        if !rotation.iter().all(|value| value.is_finite()) {
            return Err(SliceError::InvalidInput(
                "rotation angles must be finite".into(),
            ));
        }
        let selected = self.selected(instances)?;
        let keys = selection::selection_keys_of_instances(
            &self.project,
            &selected.iter().copied().collect::<Vec<_>>(),
        );
        self.transform_selection(
            SelectionMode::Instance,
            &keys,
            SelectionOperation::Rotate { radians: rotation },
        )
    }

    /// Lay on Face: `Selection::flattening_rotate` (`Selection.cpp:1445-1470`), then
    /// `GLCanvas3D::do_rotate`, which takes the object as not sinking (`GLCanvas3D.cpp:5831-5836`).
    pub fn lay_on_face(
        &mut self,
        object: usize,
        instance: usize,
        normal: [f64; 3],
    ) -> Result<(), SliceError> {
        self.check(object, instance)?;
        if !normal.iter().all(|value| value.is_finite()) || normal.iter().all(|&value| value == 0.0)
        {
            return Err(SliceError::InvalidInput(
                "face normal must be finite and non-zero".into(),
            ));
        }
        let mut min_zs = self.min_zs();
        for (key, min_z) in &mut min_zs {
            if key.0 == object {
                *min_z = selection::SINKING_Z_THRESHOLD;
            }
        }
        let old = self.instance_transform(object, instance)?;
        flatten_instance(&mut self.project, object, instance, normal);
        selection::synchronize_unselected_instances(
            &mut self.project,
            &[((object, instance), old)],
            SyncRotationType::General,
        );
        self.finish_transform(&BTreeSet::from([object]), min_zs)?;
        Ok(())
    }

    /// Every instance's lowest point before a rotation or scale (`GLCanvas3D.cpp:5827-5842`).
    pub(in crate::plater) fn min_zs(&self) -> Vec<(InstanceKey, f64)> {
        keys(&self.project)
            .into_iter()
            .map(|key| {
                let min_z = selection::instance_bounding_box(&self.project, key).0[2];
                (key, min_z)
            })
            .collect()
    }

    /// What `do_rotate`, `do_scale` and `do_mirror` share after the edit (`GLCanvas3D.cpp:5882-5905`):
    /// the plates learn of every instance of the edited objects, and each instance on the plater
    /// drops onto the bed unless it stays sinking.
    pub(in crate::plater) fn finish_transform(
        &mut self,
        objects: &BTreeSet<usize>,
        min_zs: Vec<(InstanceKey, f64)>,
    ) -> Result<(), crate::SliceError> {
        let mut moved = Vec::new();
        for &object in objects {
            for instance in 0..self.project.objects()[object].instances().len() {
                let key = (object, instance);
                self.notify_instance_update_plate(key, false);
                moved.push(key);
            }
        }
        for (key, min_z) in min_zs {
            if selection::drop_after_transform(&mut self.project, key, min_z) {
                self.notify_instance_update_plate(key, false);
                moved.push(key);
            }
        }
        self.plates
            .refresh_instances_outside(&self.project, &moved)?;
        Ok(())
    }

    pub(in crate::plater) fn selected(
        &self,
        instances: &[(usize, usize)],
    ) -> Result<BTreeSet<InstanceKey>, SliceError> {
        instances
            .iter()
            .map(|&(object, instance)| {
                self.check(object, instance)?;
                Ok((object, instance))
            })
            .collect()
    }
}
