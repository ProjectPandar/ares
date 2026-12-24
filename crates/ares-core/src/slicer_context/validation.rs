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
