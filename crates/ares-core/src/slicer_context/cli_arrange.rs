use super::{CliSavedProjectTransform, SlicerContext};

/// CLI `--arrange` decision (`OrcaSlicer.cpp:5051-5066`): `0` disables,
/// `1` forces, any other value keeps the load decision.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum CliArrangeMode {
    #[default]
    Auto,
    Force,
    Disable,
}

impl CliArrangeMode {
    pub const fn forced(self) -> bool {
        matches!(self, Self::Force)
    }

    pub const fn disabled(self) -> bool {
        matches!(self, Self::Disable)
    }
}

impl From<bool> for CliArrangeMode {
    fn from(forced: bool) -> Self {
        if forced { Self::Force } else { Self::Auto }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct CliLoadPlacement<'a> {
    pub enable_timelapse: bool,
    pub bed_reduction: Option<&'a dyn Fn([i32; 3], [i32; 3])>,
}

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
    pub fn with_cli_arrange_mode(mut self, mode: CliArrangeMode) -> Self {
        self.cli_arrange = mode;
        self
    }

    /// Marks direct CLI slicing of loaded 3MF inputs: non-Bambu inputs take
    /// the load grounding and arrangement decision of the CLI load branch.
    #[must_use]
    pub fn with_cli_load_placement(mut self, enabled: bool) -> Self {
        self.cli_load_placement = enabled;
        self
    }

    /// Reports a reduced printable size during saved project loading, before export.
    #[must_use]
    pub fn with_cli_bed_reduction(mut self, report: &'a dyn Fn([i32; 3], [i32; 3])) -> Self {
        self.cli_bed_reduction = Some(report);
        self
    }

    pub(crate) fn cli_placement(&self) -> Option<CliLoadPlacement<'a>> {
        self.cli_load_placement.then_some(CliLoadPlacement {
            enable_timelapse: self.enable_timelapse,
            bed_reduction: self.cli_bed_reduction,
        })
    }

    pub(crate) fn cli_bed_reduction(&self) -> Option<&'a dyn Fn([i32; 3], [i32; 3])> {
        self.cli_bed_reduction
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

    /// Forces CLI orientation of each selected plate before arrangement and slicing.
    #[must_use]
    pub fn with_cli_orient(mut self, orient: bool) -> Self {
        self.cli_orient = orient;
        self
    }
}
