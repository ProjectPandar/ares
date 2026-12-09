use std::fmt;

use super::SlicerContext;
use crate::PrintWarning;

/// `PrintBase::SlicingStatus` (`PrintBase.hpp:443–481`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlicingStatus<'a> {
    pub percent: i32,
    pub text: &'a str,
    pub flags: u32,
}

impl SlicingStatus<'_> {
    pub const DEFAULT: u32 = 0;
    /// The slices changed; a viewer reloads the object shells.
    pub const RELOAD_SCENE: u32 = 1 << 1;
    pub const UPDATE_PRINT_STEP_WARNINGS: u32 = 1 << 4;
    pub const UPDATE_PRINT_OBJECT_STEP_WARNINGS: u32 = 1 << 5;
}

impl<'a> SlicerContext<'a> {
    /// Receives progress in the order `Print::process` reports it.
    pub fn set_status_callback(&mut self, callback: &'a mut dyn FnMut(&SlicingStatus<'_>)) {
        self.status = Some(callback);
        self.include_warning_statuses = false;
    }

    /// Also receives ported print and print-object warning statuses at detection.
    pub fn set_status_callback_with_warnings(
        &mut self,
        callback: &'a mut dyn FnMut(&SlicingStatus<'_>),
    ) {
        self.status = Some(callback);
        self.include_warning_statuses = true;
    }

    /// `PrintBase::set_status` (`PrintBase.cpp:123–128`). The text is formatted only when a
    /// callback is registered.
    pub(crate) fn set_status(&mut self, percent: i32, text: fmt::Arguments<'_>, flags: u32) {
        let Some(callback) = self.status.as_mut() else {
            return;
        };
        let formatted;
        let text = match text.as_str() {
            Some(text) => text,
            None => {
                formatted = text.to_string();
                &formatted
            }
        };
        callback(&SlicingStatus {
            percent,
            text,
            flags,
        });
    }

    pub(crate) fn report_object_warning(&mut self, warning: &PrintWarning) {
        self.report_warning(warning, SlicingStatus::UPDATE_PRINT_OBJECT_STEP_WARNINGS);
    }

    pub(crate) fn report_print_warning(&mut self, warning: &PrintWarning) {
        self.report_warning(warning, SlicingStatus::UPDATE_PRINT_STEP_WARNINGS);
    }

    /// `PrintBase::status_update_warnings` (`PrintBase.cpp:131–139,165–169`).
    fn report_warning(&mut self, warning: &PrintWarning, flags: u32) {
        if self.include_warning_statuses
            && let Some(callback) = self.status.as_mut()
        {
            callback(&SlicingStatus {
                percent: -1,
                text: &warning.message,
                flags,
            });
        }
    }
}
