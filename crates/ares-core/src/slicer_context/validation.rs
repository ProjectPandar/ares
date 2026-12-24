use super::SlicerContext;
use crate::ValidationWarning;

impl<'a> SlicerContext<'a> {
    /// Receives a selected saved CLI plate's successful validation advisories before slicing.
    #[must_use]
    pub fn with_validation_warning(mut self, callback: &'a mut dyn FnMut(&str)) -> Self {
        self.validation_warning = Some(callback);
        self
    }

    pub(crate) fn report_validation_warnings(&mut self, warnings: &[ValidationWarning]) {
        for warning in warnings {
            self.validation_warnings.push(warning.clone());
            if let Some(callback) = &mut self.validation_warning {
                callback(&warning.message);
            }
        }
    }

    pub(crate) fn take_validation_warnings(&mut self) -> Vec<ValidationWarning> {
        std::mem::take(&mut self.validation_warnings)
    }
}
