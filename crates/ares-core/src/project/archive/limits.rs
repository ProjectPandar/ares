#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ArchiveLimits {
    pub max_entries: usize,
    pub max_directory_size: usize,
}

impl ArchiveLimits {
    pub(crate) const PROJECT: Self = Self {
        max_entries: u32::MAX as usize,
        max_directory_size: u32::MAX as usize,
    };
}
