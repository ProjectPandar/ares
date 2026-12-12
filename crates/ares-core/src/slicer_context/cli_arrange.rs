use super::{CliSavedProjectTransform, SlicerContext};

impl<'a> SlicerContext<'a> {
    /// Allows CLI arrangement to rotate instances in a loaded-settings STL or saved-project slice.
    #[must_use]
    pub fn with_cli_arrange_rotations(mut self, allow_rotations: bool) -> Self {
        self.cli_arrange_rotations = allow_rotations;
        self
    }

    /// Overrides whether saved-project arrangement may mix material sets on one plate.
    #[must_use]
    pub fn with_cli_allow_multicolor_oneplate(mut self, allow: Option<bool>) -> Self {
        self.cli_allow_multicolor_oneplate = allow;
        self
    }

    /// Overrides axis alignment for arranged direct STL batches.
    #[must_use]
    pub fn with_cli_align_to_y_axis(mut self, align_to_y_axis: Option<bool>) -> Self {
        self.cli_align_to_y_axis = align_to_y_axis;
        self
    }

    /// Requests explicit arrangement for saved-project CLI slicing.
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

    /// Lifts saved-project objects to the bed after transforms and arranging.
    #[must_use]
    pub fn with_cli_ensure_on_bed(mut self, enabled: bool) -> Self {
        self.cli_ensure_on_bed = enabled;
        self
    }

    pub(crate) fn cli_saved_transforms(&self) -> &'a [CliSavedProjectTransform] {
        self.cli_saved_transforms
    }

    pub(crate) fn cli_ensure_on_bed(&self) -> bool {
        self.cli_ensure_on_bed
    }
}
