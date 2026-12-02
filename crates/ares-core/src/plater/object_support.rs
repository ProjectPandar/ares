use super::PlaterSession;
use crate::{OrcaBool, SliceError};

impl PlaterSession {
    /// Sets or erases an object's Enable support override (`TabPrintModel::on_value_change`).
    pub fn set_object_support(
        &mut self,
        object: usize,
        enabled: Option<bool>,
    ) -> Result<(), SliceError> {
        self.project
            .set_object_support(object, enabled.map(OrcaBool))
    }
}
