//! `PlaterSession` brim-ears operations and view access.

use super::state::{
    BRIM_EAR_RADIUS_MAX, BRIM_EAR_RADIUS_MIN, BrimEarsEdit, BrimEarsView, MAX_ANGLE_MAX,
    MAX_ANGLE_MIN,
};
use crate::SliceError;
use crate::plater::PlaterSession;

impl PlaterSession {
    pub fn brim_ears_view(&self) -> Option<BrimEarsView> {
        let edit = self.brim_ears_edit()?;
        let mut view = edit.view(self.project());
        view.brim_not_painted = self.brim_not_painted(view.object_id);
        Some(view)
    }

    fn brim_not_painted(&self, object_id: u32) -> bool {
        let Some(object) = self
            .project()
            .objects()
            .iter()
            .find(|object| object.id() == object_id)
        else {
            return true;
        };
        let effective = self
            .process_overrides()
            .tokens("brim_type")
            .and_then(|tokens| (tokens.len() == 1).then(|| tokens[0].clone()))
            .and_then(|token| crate::decode_config_value(crate::OptionValueKind::Enum, &token).ok())
            .and_then(|json| serde_json::from_str::<crate::ProcessBrimType>(&json).ok())
            .or(object.object_overrides().brim_type)
            .unwrap_or(self.project().settings().process.object.brim_type);
        effective != crate::ProcessBrimType::Painted
    }

    pub fn open_brim_ears(
        &mut self,
        object: usize,
        instance: usize,
    ) -> Result<BrimEarsView, SliceError> {
        let mut prefs = self.brim_ears_prefs().clone();
        let edit = BrimEarsEdit::open(self, object, instance, &prefs)?;
        prefs.new_point_head_radius = Some(edit.new_point_head_radius);
        self.set_brim_ears_prefs(prefs);
        self.set_brim_ears_edit(edit);
        Ok(self.brim_ears_view().expect("brim ears edit is open"))
    }

    pub fn close_brim_ears(&mut self) -> Result<(), SliceError> {
        let Some(mut edit) = self.take_brim_ears_edit() else {
            return Ok(());
        };
        edit.write_cache(self.project_mut())?;
        let mut prefs = self.brim_ears_prefs().clone();
        prefs.new_point_head_radius = Some(edit.new_point_head_radius);
        prefs.max_angle = edit.max_angle;
        prefs.detection_radius = edit.detection_radius;
        self.set_brim_ears_prefs(prefs);
        Ok(())
    }

    pub fn brim_ears_add(&mut self, pos_on_object: [f32; 3]) -> Result<bool, SliceError> {
        let (radius, normal) = {
            let edit = self
                .brim_ears_edit()
                .ok_or_else(|| SliceError::InvalidInput("brim ears is not open".into()))?;
            let transform =
                BrimEarsEdit::object_transform(self.project(), edit.object_id, edit.instance)?;
            let inverse = transform
                .without_translation()
                .try_inverse_affine()
                .ok_or_else(|| {
                    SliceError::InvalidInput("brim ears instance transform is singular".into())
                })?;
            let normal_point = inverse.transform_point(crate::Point3d::new(0.0, 0.0, 1.0));
            (
                edit.new_point_head_radius,
                [
                    normal_point.x as f32,
                    normal_point.y as f32,
                    normal_point.z as f32,
                ],
            )
        };
        let mut edit = self
            .take_brim_ears_edit()
            .ok_or_else(|| SliceError::InvalidInput("brim ears is not open".into()))?;
        let result = edit.add(self.project_mut(), pos_on_object, radius, normal);
        self.set_brim_ears_edit(edit);
        result
    }

    pub fn brim_ears_select(&mut self, index: usize) -> Result<(), SliceError> {
        let radius = {
            let edit = self
                .brim_ears_edit_mut()
                .ok_or_else(|| SliceError::InvalidInput("brim ears is not open".into()))?;
            edit.select(index)?;
            edit.new_point_head_radius
        };
        let mut prefs = self.brim_ears_prefs().clone();
        prefs.new_point_head_radius = Some(radius);
        self.set_brim_ears_prefs(prefs);
        Ok(())
    }

    pub fn brim_ears_unselect(&mut self, index: usize) -> Result<(), SliceError> {
        self.brim_ears_edit_mut()
            .ok_or_else(|| SliceError::InvalidInput("brim ears is not open".into()))?
            .unselect(index)
    }

    pub fn brim_ears_clear_selection(&mut self) -> Result<(), SliceError> {
        self.brim_ears_edit_mut()
            .ok_or_else(|| SliceError::InvalidInput("brim ears is not open".into()))?
            .select_none();
        Ok(())
    }

    pub fn brim_ears_select_all(&mut self) -> Result<(), SliceError> {
        let radius = {
            let edit = self
                .brim_ears_edit_mut()
                .ok_or_else(|| SliceError::InvalidInput("brim ears is not open".into()))?;
            edit.select_all();
            edit.new_point_head_radius
        };
        let mut prefs = self.brim_ears_prefs().clone();
        prefs.new_point_head_radius = Some(radius);
        self.set_brim_ears_prefs(prefs);
        Ok(())
    }

    pub fn brim_ears_drag_start(&mut self, index: Option<usize>) -> Result<(), SliceError> {
        self.brim_ears_edit_mut()
            .ok_or_else(|| SliceError::InvalidInput("brim ears is not open".into()))?
            .begin_drag(index)
    }

    pub fn brim_ears_drag_to(&mut self, pos_on_object: [f32; 3]) -> Result<(), SliceError> {
        let mut edit = self
            .take_brim_ears_edit()
            .ok_or_else(|| SliceError::InvalidInput("brim ears is not open".into()))?;
        let result = edit.drag_to(self.project(), pos_on_object);
        self.set_brim_ears_edit(edit);
        result
    }

    pub fn brim_ears_drag_moved(&self) -> bool {
        self.brim_ears_edit().is_some_and(BrimEarsEdit::drag_moved)
    }

    pub fn brim_ears_drag_prepare_snapshot(&mut self) -> Result<bool, SliceError> {
        let edit = self
            .brim_ears_edit_mut()
            .ok_or_else(|| SliceError::InvalidInput("brim ears is not open".into()))?;
        Ok(edit.drag_prepare_snapshot())
    }

    pub fn brim_ears_drag_end(&mut self) -> Result<bool, SliceError> {
        let edit = self
            .brim_ears_edit_mut()
            .ok_or_else(|| SliceError::InvalidInput("brim ears is not open".into()))?;
        let moved = edit.drag_moved() || edit.drag_backup.is_some();
        edit.end_drag();
        Ok(moved)
    }

    pub fn brim_ears_delete_selected(&mut self) -> Result<(), SliceError> {
        let mut edit = self
            .take_brim_ears_edit()
            .ok_or_else(|| SliceError::InvalidInput("brim ears is not open".into()))?;
        let result = edit.delete_selected(self.project_mut());
        self.set_brim_ears_edit(edit);
        result
    }

    pub fn brim_ears_delete_all(&mut self) -> Result<bool, SliceError> {
        let mut edit = self
            .take_brim_ears_edit()
            .ok_or_else(|| SliceError::InvalidInput("brim ears is not open".into()))?;
        let result = edit.delete_all(self.project_mut());
        self.set_brim_ears_edit(edit);
        result
    }

    pub fn brim_ears_set_new_radius(&mut self, value: f32) -> Result<(), SliceError> {
        let value = {
            let edit = self
                .brim_ears_edit_mut()
                .ok_or_else(|| SliceError::InvalidInput("brim ears is not open".into()))?;
            edit.new_point_head_radius = value.clamp(BRIM_EAR_RADIUS_MIN, BRIM_EAR_RADIUS_MAX);
            edit.new_point_head_radius
        };
        let mut prefs = self.brim_ears_prefs().clone();
        prefs.new_point_head_radius = Some(value);
        self.set_brim_ears_prefs(prefs);
        Ok(())
    }

    pub fn brim_ears_set_selected_radius(&mut self, value: f32) -> Result<(), SliceError> {
        let mut edit = self
            .take_brim_ears_edit()
            .ok_or_else(|| SliceError::InvalidInput("brim ears is not open".into()))?;
        let result = edit.set_selected_radius(self.project_mut(), value);
        let radius = edit.new_point_head_radius;
        self.set_brim_ears_edit(edit);
        if result.is_ok() {
            let mut prefs = self.brim_ears_prefs().clone();
            prefs.new_point_head_radius = Some(radius);
            self.set_brim_ears_prefs(prefs);
        }
        result
    }

    pub fn brim_ears_wheel_radius(&mut self, up: bool) -> Result<(), SliceError> {
        let old = self
            .brim_ears_edit()
            .ok_or_else(|| SliceError::InvalidInput("brim ears is not open".into()))?
            .new_point_head_radius;
        let value = if up {
            (old + 0.1_f32).min(BRIM_EAR_RADIUS_MAX)
        } else {
            (old - 0.1_f32).max(BRIM_EAR_RADIUS_MIN)
        };
        self.brim_ears_set_selected_radius(value)
    }

    pub fn brim_ears_set_max_angle(&mut self, value: f32) -> Result<(), SliceError> {
        let angle = {
            let edit = self
                .brim_ears_edit_mut()
                .ok_or_else(|| SliceError::InvalidInput("brim ears is not open".into()))?;
            edit.max_angle = value.clamp(MAX_ANGLE_MIN, MAX_ANGLE_MAX);
            edit.max_angle
        };
        let mut prefs = self.brim_ears_prefs().clone();
        prefs.max_angle = angle;
        self.set_brim_ears_prefs(prefs);
        Ok(())
    }

    pub fn brim_ears_set_detection_radius(&mut self, value: f32) -> Result<(), SliceError> {
        let radius = {
            let edit = self
                .brim_ears_edit_mut()
                .ok_or_else(|| SliceError::InvalidInput("brim ears is not open".into()))?;
            edit.detection_radius = value.clamp(0.0, edit.detection_radius_max as f32);
            edit.detection_radius
        };
        let mut prefs = self.brim_ears_prefs().clone();
        prefs.detection_radius = radius;
        self.set_brim_ears_prefs(prefs);
        Ok(())
    }

    pub fn brim_ears_auto_generate_area(&mut self, area: usize) -> Result<bool, SliceError> {
        let mut edit = self
            .take_brim_ears_edit()
            .ok_or_else(|| SliceError::InvalidInput("brim ears is not open".into()))?;
        let result = edit.auto_generate_area(self.project_mut(), area);
        self.set_brim_ears_edit(edit);
        result
    }

    pub fn brim_ears_auto_generate_finish(&mut self) -> Result<(), SliceError> {
        let (object_id, instance) = {
            let edit = self
                .brim_ears_edit()
                .ok_or_else(|| SliceError::InvalidInput("brim ears is not open".into()))?;
            (edit.object_id, edit.instance)
        };
        let transform = BrimEarsEdit::object_transform(self.project(), object_id, instance)?;
        let mut edit = self
            .take_brim_ears_edit()
            .ok_or_else(|| SliceError::InvalidInput("brim ears is not open".into()))?;
        let result = edit.auto_generate_finish(transform);
        self.set_brim_ears_edit(edit);
        result
    }

    pub fn brim_ears_set_brim_type_painted(&mut self) -> Result<(), SliceError> {
        let Some(object_id) = self.brim_ears_edit().map(|edit| edit.object_id) else {
            return Ok(());
        };
        let object = self
            .project()
            .objects()
            .iter()
            .position(|object| object.id() == object_id)
            .ok_or_else(|| SliceError::InvalidInput("No such brim ears object".into()))?;
        self.set_object_option(object, "brim_type", Some("painted"))
    }
}
