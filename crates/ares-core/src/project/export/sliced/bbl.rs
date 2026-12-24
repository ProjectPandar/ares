use super::CliSavedSlicedProject;

impl CliSavedSlicedProject<'_> {
    pub fn is_bbl_family_3mf(&self) -> bool {
        self.loaded.is_bbl_family_3mf()
    }
}
