use super::CliSavedSlicedProject;
use crate::{SliceError, project_slice::SavedArchiveConfig};

impl<'a> CliSavedSlicedProject<'a> {
    pub fn admit(input: &'a [u8], allow_newer_file: bool) -> Result<Self, SliceError> {
        Self::open(input, !allow_newer_file, SavedArchiveConfig::Cli)
    }

    pub fn check_post_process(&self) -> Result<(), SliceError> {
        self.loaded.validate_post_process()
    }
}
