use super::SlicerContext;

impl<'a> SlicerContext<'a> {
    /// Receives a selected saved CLI plate's successful validation advisories before slicing.
    #[must_use]
    pub fn with_validation_warning(mut self, callback: &'a mut dyn FnMut(&str)) -> Self {
        self.validation_warning = Some(callback);
        self
    }

    pub(crate) fn report_validation_warnings(&mut self, warnings: &[&str]) {
        for warning in warnings {
            self.validation_warnings.push((*warning).to_owned());
            if let Some(callback) = &mut self.validation_warning {
                callback(warning);
            }
        }
    }

    pub(crate) fn take_validation_warnings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.validation_warnings)
    }
}
