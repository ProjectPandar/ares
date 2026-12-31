//! Object menu `Subdivision mesh (Lost color)` (`GUI_ObjectList.cpp:6608-6705`,
//! `GUI_Factories.cpp:2410-2416`).

use super::PlaterSession;
use crate::SliceError;

/// `show_smooth_mesh_error_dlg` message when `TriangleMeshDeal::smooth_triangle_mesh` reports `ok = false`.
pub fn smooth_mesh_error_notice(name: &str) -> String {
    format!("\"{name}\" part's mesh contains errors. Please repair it first.")
}

impl PlaterSession {
    /// Subdivides the whole object (`volume = None`) or the selected part (`volume = Some(id)`)
    /// in one undo snapshot owned by the caller; returns a first volume error notice if any.
    pub fn smooth_mesh(
        &mut self,
        object: u32,
        volume: Option<u32>,
        keep_painting: bool,
    ) -> Result<Option<String>, SliceError> {
        let notice = self
            .project
            .smooth_mesh_volumes(object, volume, keep_painting)?;
        self.paint_edits
            .retain(|(object_id, _, _), _| *object_id != object);
        if !self.split_objects.contains(&object) {
            self.split_objects.push(object);
        }
        Ok(notice)
    }
}
