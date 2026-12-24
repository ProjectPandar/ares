use super::CliSavedSlicedProject;
use crate::{SliceError, project_slice::SavedArchiveConfig};

impl<'a> CliSavedSlicedProject<'a> {
    pub fn admit(
        input: &'a [u8],
        filename: &str,
        allow_newer_file: bool,
    ) -> Result<Self, SliceError> {
        Self::open(input, filename, !allow_newer_file, SavedArchiveConfig::Cli)
    }
}
