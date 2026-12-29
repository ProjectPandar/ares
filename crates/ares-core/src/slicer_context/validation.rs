use super::SlicerContext;
use crate::ValidationWarning;

impl<'a> SlicerContext<'a> {
    /// Receives each validation advisory before slicing (`Plater.cpp:11519-11521`).
    #[must_use]
    pub fn with_validation_warning(
        mut self,
        callback: &'a mut dyn FnMut(&ValidationWarning),
    ) -> Self {
        self.validation_warning = Some(callback);
        self
    }

    pub(crate) fn report_validation_warnings(&mut self, warnings: &[ValidationWarning]) {
        for warning in warnings {
            self.validation_warnings.push(warning.clone());
            if let Some(callback) = &mut self.validation_warning {
                callback(warning);
            }
        }
    }

    pub(crate) fn take_validation_warnings(&mut self) -> Vec<ValidationWarning> {
        std::mem::take(&mut self.validation_warnings)
    }
}

impl<'a> SlicerContext<'a> {
    /// Sets the print's action-local `no_check` flag (OrcaSlicer.cpp:6988).
    #[must_use]
    pub fn with_no_check(mut self, no_check: bool) -> Self {
        self.no_check = no_check;
        self
    }

    /// Enables the saved-project CLI warning check between processing and export.
    #[must_use]
    pub fn with_cli_warning_admission(mut self, strict: bool) -> Self {
        self.cli_warning_strict = Some(strict);
        self
    }

    /// Runs the multi-action CLI preparation pass without applying the plate.
    #[must_use]
    pub fn with_cli_precheck(mut self, precheck: bool) -> Self {
        self.cli_precheck = precheck;
        self
    }

    #[must_use]
    pub fn with_cli_stop_after_validation(mut self, stop: bool) -> Self {
        self.cli_stop_after_validation = stop;
        self
    }

    pub fn cli_precheck_enabled(&self) -> bool {
        self.cli_precheck
    }
}
