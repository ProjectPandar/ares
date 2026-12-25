//! The two ways to free the parts of a cut object (`ObjectList::del_from_cut_object`,
//! `GUI_ObjectList.cpp:2969-2996`; `docs/architecture/2026-12-25-plater-cut-info.md`).

use super::PlaterSession;
use crate::project::CutIdentity;
use crate::{ProjectVolumeType, SliceError};

impl PlaterSession {
    /// `ObjectList::invalidate_cut_info_for_object` (`GUI_ObjectList.cpp:3690-3708`): the objects of
    /// the same cut are no longer cut objects, and their connectors become plain parts.
    pub fn invalidate_cut_info(&mut self, object: usize) -> Result<(), SliceError> {
        if let Some(cut) = self.cut_identity(object)? {
            self.project.invalidate_cut(cut);
        }
        Ok(())
    }

    /// `ObjectList::delete_all_connectors_for_object` (`GUI_ObjectList.cpp:3720-3754`): the
    /// connectors of every object of the same cut go, and with them the objects left without a
    /// solid. The cut stays valid.
    pub fn delete_all_connectors(&mut self, object: usize) -> Result<(), SliceError> {
        let Some(cut) = self.cut_identity(object)? else {
            return Ok(());
        };
        for object in (0..self.project.objects().len()).rev() {
            if self.project.objects()[object].cut_identity() != Some(cut) {
                continue;
            }
            self.project.delete_connectors(object);
            let mut volumes = self.project.objects()[object].volumes().iter();
            if volumes.any(|volume| volume.volume_type() == ProjectVolumeType::ModelPart) {
                self.changed_parts(object);
            } else {
                self.delete_object(object)?;
            }
        }
        Ok(())
    }

    fn cut_identity(&self, object: usize) -> Result<Option<CutIdentity>, SliceError> {
        self.project
            .objects()
            .get(object)
            .map(|object| object.cut_identity())
            .ok_or_else(|| SliceError::InvalidInput(format!("there is no object {object}")))
    }
}
