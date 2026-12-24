use super::CliSavedSlicedProject;
use crate::{SliceError, project_slice::SavedArchiveConfig};

impl<'a> CliSavedSlicedProject<'a> {
    pub fn admit(input: &'a [u8], allow_newer_file: bool) -> Result<Self, SliceError> {
        Self::admit_named(input, allow_newer_file, "")
    }

    pub fn admit_named(
        input: &'a [u8],
        allow_newer_file: bool,
        filename: &str,
    ) -> Result<Self, SliceError> {
        Self::open(input, !allow_newer_file, SavedArchiveConfig::Cli, filename)
    }
}
