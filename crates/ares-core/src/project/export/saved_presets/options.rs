use super::CliUnsliced3mf;
use crate::CliSavedProjectTransform;

impl CliUnsliced3mf<'_> {
    /// Add CLI `--metadata-name` entries to the exported model metadata.
    #[must_use]
    pub fn with_model_metadata(mut self, metadata: &[(String, String)]) -> Self {
        self.model_metadata.extend_from_slice(metadata);
        self
    }

    /// Repair the composed saved project's volumes before orientation and arrangement.
    #[must_use]
    pub fn with_volume_repair(mut self, repair: bool) -> Self {
        self.repair = repair;
        self
    }

    /// Omit the model members from an unsliced export (`--min-save`).
    #[must_use]
    pub fn with_min_save(mut self, min_save: bool) -> Self {
        self.min_save = min_save;
        self
    }

    /// The volume transforms in command-line order, and `--ensure-on-bed` after the
    /// orientation and the arrangement.
    #[must_use]
    pub fn with_object_options(
        mut self,
        transforms: Vec<CliSavedProjectTransform>,
        ensure_on_bed: bool,
    ) -> Self {
        self.transforms = transforms;
        self.ensure_on_bed = ensure_on_bed;
        self
    }
}
