use super::CliSavedSlicedProject;
use crate::SliceError;

impl CliSavedSlicedProject<'_> {
    pub fn repair_volumes(&mut self) -> Result<(), SliceError> {
        self.loaded.project_mut().repair_volumes()
    }
}
