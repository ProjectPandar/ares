use super::CliUnsliced3mf;
use crate::CliSavedProjectTransform;

impl CliUnsliced3mf<'_> {
    /// Add CLI `--metadata-name` entries to the exported model metadata.
    #[must_use]
    pub fn with_model_metadata(mut self, metadata: &[(String, String)]) -> Self {
        self.model_metadata.extend_from_slice(metadata);
        self
    }

    /// Omit the model members from an unsliced export (`--min-save`).
    #[must_use]
    pub fn with_min_save(mut self, min_save: bool) -> Self {
        self.min_save = min_save;
        self
    }

    /// Record CLI `--enable-timelapse` (`OrcaSlicer.cpp:1593-1595,4305-4320`).
    #[must_use]
    pub fn with_enable_timelapse(mut self, enable_timelapse: bool) -> Self {
        self.enable_timelapse = enable_timelapse;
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

impl CliUnsliced3mf<'_> {
    /// Per-input `--clone-objects` counts for direct model imports.
    #[must_use]
    pub fn with_clone_objects(mut self, clone_objects: &[i32]) -> Self {
        self.clone_objects.extend_from_slice(clone_objects);
        self
    }

    /// Per-input one-based `--load-filament-ids` slots for direct model imports.
    #[must_use]
    pub fn with_load_filament_ids(mut self, load_filament_ids: &[i32]) -> Self {
        self.load_filament_ids.extend_from_slice(load_filament_ids);
        self
    }

    /// `--repetitions` admission and config-validation stop for the unsliced export route.
    #[must_use]
    pub fn with_repetitions(mut self, repetitions: i32, stop_after_validation: bool) -> Self {
        self.repetitions = repetitions;
        self.stop_after_validation = stop_after_validation;
        self
    }
}
