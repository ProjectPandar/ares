use super::PlaterSession;
use crate::Project;
use crate::brim_ears::{BrimEarsEdit, BrimEarsPrefs};

impl PlaterSession {
    pub(crate) fn project_mut(&mut self) -> &mut Project {
        &mut self.project
    }

    pub(crate) fn process_overrides(&self) -> &crate::ConfigOverrides {
        &self.global_process_overrides
    }

    pub(crate) fn brim_ears_edit(&self) -> Option<&BrimEarsEdit> {
        self.brim_ears.as_ref()
    }

    pub(crate) fn brim_ears_edit_mut(&mut self) -> Option<&mut BrimEarsEdit> {
        self.brim_ears.as_mut()
    }

    pub(crate) fn take_brim_ears_edit(&mut self) -> Option<BrimEarsEdit> {
        self.brim_ears.take()
    }

    pub(crate) fn set_brim_ears_edit(&mut self, edit: BrimEarsEdit) {
        self.brim_ears = Some(edit);
    }

    pub(crate) fn brim_ears_prefs(&self) -> &BrimEarsPrefs {
        &self.brim_ears_prefs
    }

    pub(crate) fn set_brim_ears_prefs(&mut self, prefs: BrimEarsPrefs) {
        self.brim_ears_prefs = prefs;
    }
}
