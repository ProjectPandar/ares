use crate::{CalibMode, CalibParams};

impl super::SlicerContext<'_> {
    #[must_use]
    pub(crate) fn with_gui_toolpath_outside_ok(mut self, enabled: bool) -> Self {
        self.gui_toolpath_outside_ok = enabled;
        self
    }
}

impl super::SlicerContext<'_> {
    /// `Print::set_calib_params` (`Print.cpp:661-663`): sets calibration for this slice.
    pub fn with_calibration_params(mut self, params: CalibParams) -> Self {
        self.calibration = (params.mode != CalibMode::None).then_some(params);
        self
    }
}
