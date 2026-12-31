//! Object menu Copy/Paste Process Settings (`GUI_ObjectList.cpp:1398-1494`,
//! `GUI_Factories.cpp:2529-2544`).

use super::PlaterSession;
use crate::project::ProcessSettingsClipboard;
pub use crate::project::ProcessSettingsTarget;
use crate::{ProfileRequest, SliceError};

impl PlaterSession {
    pub fn copy_process_settings(
        &mut self,
        target: ProcessSettingsTarget,
    ) -> Result<bool, SliceError> {
        let (kind, options) = self.project.process_settings_copy(target)?;
        self.process_settings_clipboard = Some(ProcessSettingsClipboard { kind, options });
        Ok(true)
    }

    pub fn can_paste_process_settings(&self, targets: &[ProcessSettingsTarget]) -> bool {
        let Some(clipboard) = &self.process_settings_clipboard else {
            return false;
        };
        targets
            .first()
            .is_some_and(|target| target.kind() == clipboard.kind)
    }

    pub fn paste_process_settings<'a>(
        &mut self,
        targets: &[ProcessSettingsTarget],
        request: impl ProfileRequest<'a>,
    ) -> Result<bool, SliceError> {
        if !self.can_paste_process_settings(targets) {
            return Ok(false);
        }
        let clipboard = self
            .process_settings_clipboard
            .as_ref()
            .expect("checked clipboard")
            .clone();
        let global =
            self.with_profile_project(request, |project| project.global_process_tokens())?;
        self.project
            .process_settings_paste(targets, &clipboard, &global)
    }
}
