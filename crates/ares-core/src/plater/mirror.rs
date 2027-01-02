//! The object menu's "Mirror" (`GUI_Factories.cpp:1351-1364` at v2.5.0-beta `345efec64`):
//! `GLCanvas3D::mirror_selection` (`GLCanvas3D.cpp:3152-3162`), `Selection::mirror`
//! (`Selection.cpp:1708-1712`) and `GLCanvas3D::do_mirror` (`GLCanvas3D.cpp:6010-6092`). See
//! `docs/architecture/web-plater-mirror.md`.

use super::selection::TransformationType;
use super::session::{check_axis, keys};
use super::{CoordinateType, PlaterSession, SelectionKey, SelectionMode, SelectionOperation};
use crate::SliceError;

impl PlaterSession {
    /// `Selection::mirror` in Volume mode (`Selection.cpp:1716-1720`, `scale_and_translate` `:1680-1700`) through
    /// `GLCanvas3D::mirror_selection` (`GLCanvas3D.cpp:3216-3226`): the chosen parts are scaled by -1 on the world
    /// `axis`, one part about its own origin, several about the centre of their common box.
    pub fn mirror_parts(&mut self, keys: &[SelectionKey], axis: usize) -> Result<(), SliceError> {
        let axis = check_axis(axis)?;
        self.transform_selection(
            SelectionMode::Volume,
            keys,
            SelectionOperation::Scale {
                factor: std::array::from_fn(|index| if index == axis { -1.0 } else { 1.0 }),
                coordinates: CoordinateType::World,
                absolute: false,
            },
        )
    }

    /// Mirrors an instance along `axis` (0 X, 1 Y, 2 Z) about its centre (`Plater::mirror`): a
    /// relative world scale by -1 on the axis, then `do_mirror`, which also notifies the plate list
    /// of every instance (`:6077-6079`).
    pub fn mirror(
        &mut self,
        object: usize,
        instance: usize,
        axis: usize,
    ) -> Result<(), SliceError> {
        self.check(object, instance)?;
        let axis = check_axis(axis)?;
        let mirror = std::array::from_fn(|index| if index == axis { -1.0 } else { 1.0 });
        self.scale_and_drop(
            (object, instance),
            (mirror, TransformationType::Relative),
            CoordinateType::World,
        )?;
        for key in keys(&self.project) {
            self.notify_instance_update(key, false);
        }
        Ok(())
    }
}
