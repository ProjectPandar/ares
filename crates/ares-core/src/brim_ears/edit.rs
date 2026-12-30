//! Manual `GLGizmoBrimEars` point edits.

use super::BrimPoint;
use super::state::{BRIM_EAR_RADIUS_MAX, BRIM_EAR_RADIUS_MIN, BrimEarEntry, BrimEarsEdit};
use crate::{SliceError, Transform3d};

const EPSILON: f32 = 1e-4;

impl BrimEarsEdit {
    pub(crate) fn add(
        &mut self,
        project: &mut crate::Project,
        pos_on_object: [f32; 3],
        radius: f32,
        normal: [f32; 3],
    ) -> Result<bool, SliceError> {
        let transform = Self::object_transform(project, self.object_id, self.instance)?;
        let world = transform.transform_point(crate::Point3d::new(
            f64::from(pos_on_object[0]),
            f64::from(pos_on_object[1]),
            f64::from(pos_on_object[2]),
        ));
        let world = crate::Point3d::new(world.x, world.y, -0.0001);
        let inverse = transform.try_inverse_affine().ok_or_else(|| {
            SliceError::InvalidInput("brim ears instance transform is singular".into())
        })?;
        let object = inverse.transform_point(world);
        let point = BrimPoint {
            position: [object.x as f32, object.y as f32, object.z as f32],
            head_front_radius: radius,
        };
        let duplicate = self.entries.iter().any(|entry| {
            entry.point.position == point.position
                && (entry.point.head_front_radius - point.head_front_radius).abs() < EPSILON
        });
        if duplicate {
            return Ok(false);
        }
        self.entries.push(BrimEarEntry {
            point,
            selected: false,
            normal,
            is_error: false,
        });
        self.find_single(transform)?;
        self.write_model(project)?;
        Ok(true)
    }

    pub(crate) fn select_none(&mut self) {
        for entry in &mut self.entries {
            entry.selected = false;
        }
        self.selection_empty = true;
    }

    pub(crate) fn select(&mut self, index: usize) -> Result<(), SliceError> {
        let entry = self
            .entries
            .get_mut(index)
            .ok_or_else(|| SliceError::InvalidInput("No such brim ear".into()))?;
        entry.selected = true;
        self.selection_empty = false;
        self.new_point_head_radius = entry.point.head_front_radius;
        Ok(())
    }

    pub(crate) fn unselect(&mut self, index: usize) -> Result<(), SliceError> {
        let entry = self
            .entries
            .get_mut(index)
            .ok_or_else(|| SliceError::InvalidInput("No such brim ear".into()))?;
        entry.selected = false;
        self.selection_empty = !self.entries.iter().any(|entry| entry.selected);
        Ok(())
    }

    pub(crate) fn select_all(&mut self) {
        if self.entries.is_empty() {
            return;
        }
        for entry in &mut self.entries {
            entry.selected = true;
        }
        self.selection_empty = false;
        self.new_point_head_radius = self.entries[0].point.head_front_radius;
    }

    pub(crate) fn begin_drag(&mut self, index: Option<usize>) -> Result<(), SliceError> {
        self.select_none();
        self.drag_index = None;
        self.drag_origin = None;
        self.drag_backup = None;
        if let Some(index) = index {
            self.select(index)?;
            self.drag_index = Some(index);
            self.drag_origin = Some(self.entries[index].clone());
        }
        Ok(())
    }

    pub(crate) fn drag_to(
        &mut self,
        project: &crate::Project,
        pos_on_object: [f32; 3],
    ) -> Result<(), SliceError> {
        let Some(index) = self.drag_index else {
            return Ok(());
        };
        let transform = Self::object_transform(project, self.object_id, self.instance)?;
        if let Some(entry) = self.entries.get_mut(index) {
            entry.point.position[0] = pos_on_object[0];
            entry.point.position[1] = pos_on_object[1];
            entry.normal = [0.0, 0.0, 1.0];
        } else {
            return Ok(());
        }
        self.find_single(transform)
    }

    pub(crate) fn drag_moved(&self) -> bool {
        let (Some(index), Some(origin)) = (self.drag_index, self.drag_origin.as_ref()) else {
            return false;
        };
        let Some(entry) = self.entries.get(index) else {
            return false;
        };
        origin.point.position != [0.0, 0.0, 0.0] && entry.point.position != origin.point.position
    }

    /// `on_stop_dragging`: temporarily restore the pre-drag cache entry for the snapshot.
    pub(crate) fn drag_prepare_snapshot(&mut self) -> bool {
        if !self.drag_moved() {
            return false;
        }
        let (Some(index), Some(origin)) = (self.drag_index, self.drag_origin.clone()) else {
            return false;
        };
        let Some(entry) = self.entries.get_mut(index) else {
            return false;
        };
        let backup = std::mem::replace(entry, origin);
        self.drag_backup = Some(backup);
        true
    }

    /// `on_stop_dragging` tail: restore the dragged cache entry; the model is written on
    /// the next `update_model_object` (delete/add/radius/close), not here.
    pub(crate) fn end_drag(&mut self) {
        let backup = self.drag_backup.take();
        if let (Some(index), Some(backup)) = (self.drag_index, backup)
            && let Some(entry) = self.entries.get_mut(index)
        {
            *entry = backup;
        }
        self.drag_index = None;
        self.drag_origin = None;
    }

    pub(crate) fn delete_selected(
        &mut self,
        project: &mut crate::Project,
    ) -> Result<(), SliceError> {
        self.entries.retain(|entry| !entry.selected);
        self.selection_empty = true;
        let transform = Self::object_transform(project, self.object_id, self.instance)?;
        self.find_single(transform)?;
        self.write_model(project)
    }

    pub(crate) fn delete_all(&mut self, project: &mut crate::Project) -> Result<bool, SliceError> {
        if self.entries.is_empty() {
            return Ok(false);
        }
        self.select_all();
        self.delete_selected(project)?;
        Ok(true)
    }

    pub(crate) fn set_selected_radius(
        &mut self,
        project: &mut crate::Project,
        value: f32,
    ) -> Result<(), SliceError> {
        let value = value.clamp(BRIM_EAR_RADIUS_MIN, BRIM_EAR_RADIUS_MAX);
        self.new_point_head_radius = value;
        let mut changed = false;
        for entry in &mut self.entries {
            if entry.selected {
                entry.point.head_front_radius = value;
                changed = true;
            }
        }
        if changed {
            let transform = Self::object_transform(project, self.object_id, self.instance)?;
            self.find_single(transform)?;
            self.write_model(project)?;
        }
        Ok(())
    }

    pub(crate) fn write_cache(&mut self, project: &mut crate::Project) -> Result<(), SliceError> {
        self.write_model(project)
    }

    pub(crate) fn auto_generate_area(
        &mut self,
        project: &mut crate::Project,
        area: usize,
    ) -> Result<bool, SliceError> {
        let polygon = self
            .first_layer
            .get(area)
            .cloned()
            .ok_or_else(|| SliceError::InvalidInput("No such brim ears area".into()))?;
        let transform = Self::object_transform(project, self.object_id, self.instance)?;
        let normal = super::auto::generated_normal(transform)?;
        let settings = super::BrimEarsAutoGenerate {
            new_point_head_radius: self.new_point_head_radius,
            max_angle: self.max_angle,
            detection_radius: self.detection_radius,
        };
        let generated = super::auto::auto_generate_area(&polygon, transform, normal, settings)?;
        let added = super::auto::append_generated(&mut self.entries, generated);
        if added {
            self.write_model(project)?;
        }
        Ok(added)
    }

    pub(crate) fn auto_generate_finish(
        &mut self,
        transform: Transform3d,
    ) -> Result<(), SliceError> {
        self.find_single(transform)
    }
}
