use super::CliSavedSlicedProject;
use crate::{SliceError, project_slice::SavedArchiveConfig};

impl<'a> CliSavedSlicedProject<'a> {
    pub fn admit(
        input: &'a [u8],
        allow_newer_file: bool,
        normative_check: bool,
    ) -> Result<Self, SliceError> {
        let project = Self::open(input, !allow_newer_file, SavedArchiveConfig::Cli)?;
        if normative_check {
            project.loaded.validate_post_process()?;
        }
        Ok(project)
    }
}
