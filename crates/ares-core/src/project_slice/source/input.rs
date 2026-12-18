use crate::CliSavedProjectTransform;

#[derive(Clone, Copy)]
pub(crate) enum ProjectInput<'a> {
    Bytes(&'a [u8]),
    ReplacementCliBytes {
        bytes: &'a [u8],
        arrange: crate::CliArrangeMode,
        allow_rotations: bool,
        align_to_y_axis: Option<bool>,
        plain_load: bool,
        skip_objects: &'a [i32],
        repetitions: i32,
    },
    SavedCliBytes {
        bytes: &'a [u8],
        placement: Option<crate::slicer_context::CliLoadPlacement<'a>>,
        arrange: crate::CliArrangeMode,
        allow_rotations: bool,
        allow_multicolor_oneplate: Option<bool>,
        align_to_y_axis: Option<bool>,
        transforms: &'a [CliSavedProjectTransform],
        ensure_on_bed: bool,
        skip_objects: &'a [i32],
        repetitions: i32,
    },
    Model(&'a crate::Project),
    SavedModel(&'a crate::Project, bool),
    /// The original model, its import decision and the presets the plater selected at open.
    ImportedThreeMf(
        &'a crate::Project,
        crate::ThreeMfImportDecision,
        Option<&'a crate::profiles::OpenedSelection>,
    ),
    Assembly(&'a crate::Assembly<'a>),
    ImportedStl(&'a crate::ImportedStl),
    ImportedObj(&'a crate::ProjectVolume),

    OptionStl {
        input: super::super::option_stl::Input<'a>,
        options: &'a crate::SliceOptions,
    },
}

impl ProjectInput<'_> {
    pub(crate) fn duplicate_count(self) -> u32 {
        let repetitions = self.repetitions();
        if repetitions <= 1 {
            0
        } else {
            u32::try_from(repetitions - 1).unwrap_or(u32::MAX)
        }
    }

    pub(crate) fn sliced_count(self) -> Option<u32> {
        let repetitions = self.repetitions();
        (repetitions > 1).then(|| u32::try_from(repetitions).unwrap_or(u32::MAX))
    }
}
