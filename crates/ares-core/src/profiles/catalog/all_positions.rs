use super::Catalog;
use crate::ProfileKind;

impl Catalog {
    /// Every catalog record position of `kind`, including presets whose
    /// `instantiation` is `false` (Template vendor sources).
    pub(in crate::profiles) fn all_positions(&self, kind: ProfileKind) -> Vec<usize> {
        self.records
            .iter()
            .enumerate()
            .filter(|(_, record)| record.kind == kind)
            .map(|(position, _)| position)
            .collect()
    }
}
