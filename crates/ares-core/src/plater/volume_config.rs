//! Part config edits exposed by the plater session (`TabPrintPart`, Tab.cpp:4350-4360).

use crate::SliceError;
use crate::plater::PlaterSession;

impl PlaterSession {
    pub fn set_volume_option(
        &mut self,
        object: usize,
        volume: usize,
        key: &str,
        value: Option<&str>,
    ) -> Result<(), SliceError> {
        self.project.set_volume_option(object, volume, key, value)
    }

    pub fn reset_volume_options(&mut self, object: usize, volume: usize) -> Result<(), SliceError> {
        self.project.reset_volume_options(object, volume)
    }
}
