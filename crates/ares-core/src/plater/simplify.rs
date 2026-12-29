//! Simplify Model apply (`GLGizmoSimplify::apply_simplify`): the browser computes the mesh in a
//! separate worker and the plater session applies it under one undo snapshot.

use super::PlaterSession;
use crate::SliceError;

impl PlaterSession {
    /// Applies a simplified mesh to volume `volume` of object `object` by their scene ids. All
    /// painting on the object's volumes is cleared and whether anything was painted is returned.
    /// The object becomes an edited object for slicing; the caller owns the undo snapshot.
    pub fn apply_simplified_mesh(
        &mut self,
        object: u32,
        volume: u32,
        mesh: crate::IndexedTriangleSet,
        keep_painting: bool,
    ) -> Result<bool, SliceError> {
        let removed = self
            .project
            .apply_simplified_mesh(object, volume, mesh, keep_painting)?;
        self.paint_edits
            .retain(|(object_id, _), _| *object_id != object);
        if !self.split_objects.contains(&object) {
            self.split_objects.push(object);
        }
        Ok(removed)
    }
}
