use super::{CliSavedProjectTransform, SlicerContext};

impl<'a> SlicerContext<'a> {
    /// Allows the global arranger to rotate a single STL in a loaded-settings CLI slice.
    #[must_use]
    pub fn with_cli_arrange_rotations(mut self, allow_rotations: bool) -> Self {
        self.cli_arrange_rotations = allow_rotations;
        self
    }

    /// Overrides axis alignment for arranged direct STL batches.
    #[must_use]
    pub fn with_cli_align_to_y_axis(mut self, align_to_y_axis: Option<bool>) -> Self {
        self.cli_align_to_y_axis = align_to_y_axis;
        self
    }

    /// Requests arrangement for a selected CLI plate sliced with its saved presets.
    #[must_use]
    pub fn with_cli_force_arrange(mut self, enabled: bool) -> Self {
        self.cli_force_arrange = enabled;
        self
    }

    /// Transforms imported volumes in argv order before packing and final plate selection.
    #[must_use]
    pub fn with_cli_saved_transforms(mut self, transforms: &'a [CliSavedProjectTransform]) -> Self {
        self.cli_saved_transforms = transforms;
        self
    }

    pub(crate) fn cli_saved_transforms(&self) -> &'a [CliSavedProjectTransform] {
        self.cli_saved_transforms
    }
}
