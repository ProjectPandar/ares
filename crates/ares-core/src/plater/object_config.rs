use super::PlaterSession;
use crate::SliceError;

impl PlaterSession {
    /// Sets (`Some`) or erases (`None`) one key of an object's config
    /// (`TabPrintModel::on_value_change`, Tab.cpp:3977-4055).
    pub fn set_object_option(
        &mut self,
        object: usize,
        key: &str,
        value: Option<&str>,
    ) -> Result<(), SliceError> {
        self.project.set_object_option(object, key, value)
    }

    /// Erases every object tab key of the object (`TabPrintModel::reset_model_config`,
    /// Tab.cpp:3927-3940).
    pub fn reset_object_options(&mut self, object: usize) -> Result<(), SliceError> {
        self.project.reset_object_options(object)
    }

    /// Sets or erases an object's Enable support override (`TabPrintModel::on_value_change`).
    pub fn set_object_support(
        &mut self,
        object: usize,
        enabled: Option<bool>,
    ) -> Result<(), SliceError> {
        let value = enabled.map(|enabled| if enabled { "1" } else { "0" });
        self.set_object_option(object, "enable_support", value)
    }
}
