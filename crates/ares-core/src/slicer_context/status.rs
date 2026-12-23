use std::fmt;

use super::SlicerContext;
use crate::{PrintWarning, SlicingNotificationType, WarningLevel};

/// `PrintBase::SlicingStatus` (`PrintBase.hpp:443–481`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlicingStatus<'a> {
    pub percent: i32,
    pub text: &'a str,
    pub flags: u32,
    pub warning_step: i32,
    pub message_type: SlicingNotificationType,
    pub warning_level: WarningLevel,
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

    /// Also receives warning statuses reported by print and print-object steps.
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
            warning_step: -1,
            message_type: SlicingNotificationType::SlicingDefaultNotification,
            warning_level: WarningLevel::NonCritical,
        });
    }

    pub(crate) fn report_object_warning(&mut self, warning: &PrintWarning) {
        self.report_warning(warning, SlicingStatus::UPDATE_PRINT_OBJECT_STEP_WARNINGS);
    }

    pub(crate) fn report_print_warning(&mut self, warning: &PrintWarning) {
        self.report_warning(warning, SlicingStatus::UPDATE_PRINT_STEP_WARNINGS);
    }

    pub(crate) fn record_export_warning(&mut self, warning: PrintWarning) {
        if self.include_warning_statuses
            && let Some(callback) = self.status.as_mut()
        {
            callback(&SlicingStatus {
                percent: -1,
                text: &warning.message,
                flags: SlicingStatus::UPDATE_PRINT_STEP_WARNINGS,
                warning_step: 2,
                message_type: warning.message_type,
                warning_level: warning.level,
            });
        }
        self.pending_export_warnings.push(warning);
    }

    pub(crate) fn pending_export_warnings(&self) -> &[crate::PrintWarning] {
        &self.pending_export_warnings
    }

    pub(crate) fn prepend_pending_export_warnings(
        &mut self,
        warnings: &mut Vec<crate::PrintWarning>,
    ) {
        if !self.pending_export_warnings.is_empty() {
            let pending = std::mem::take(&mut self.pending_export_warnings);
            warnings.splice(0..0, pending);
        }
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
                warning_step: 0,
                message_type: warning.message_type,
                warning_level: warning.level,
            });
        }
    }
}
