//! Object menu Copy/Paste Process Settings (`GUI_ObjectList.cpp:1398-1494`,
//! `GUI_Factories.cpp:2529-2544`).

use super::PlaterSession;
use crate::project::ProcessSettingsClipboard;
pub use crate::project::ProcessSettingsTarget;
use crate::{ProfileRequest, SliceError};

impl PlaterSession {
    pub fn copy_process_settings(
        &self,
        target: ProcessSettingsTarget,
    ) -> Result<ProcessSettingsClipboard, SliceError> {
        let (kind, options) = self.project.process_settings_copy(target)?;
        Ok(ProcessSettingsClipboard { kind, options })
    }

    pub fn paste_process_settings<'a>(
        &mut self,
        targets: &[ProcessSettingsTarget],
        clipboard: &ProcessSettingsClipboard,
        request: impl ProfileRequest<'a>,
    ) -> Result<bool, SliceError> {
        if !targets
            .first()
            .is_some_and(|target| target.kind() == clipboard.kind)
        {
            return Ok(false);
        }
        let global =
            self.with_profile_project(request, |project| project.global_process_tokens())?;
        self.project
            .process_settings_paste(targets, clipboard, &global)
    }
}
