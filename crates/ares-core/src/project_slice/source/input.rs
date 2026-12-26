use crate::{CliSavedProjectTransform, ConfigOverrides, profiles::RetainedConnectionFields};

pub(super) fn apply_direct_catalog(
    project: &mut crate::Project,
    (catalog, skip_modified_gcodes): (Option<&crate::PresetCatalogHandle>, bool),
    overrides: &ConfigOverrides,
    connection_fields: RetainedConnectionFields,
    preparation: &mut crate::options::flush_matrix::PreparationContext,
) -> Result<(), crate::SliceError> {
    let embedded = project.documents().project_settings_raw.clone();
    let (mut raw, retained_thumbnails) = match catalog {
        Some(catalog) => catalog.refresh_direct(&embedded, skip_modified_gcodes)?,
        None => (embedded, false),
    };
    connection_fields.apply_defaults(&mut raw)?;
    preparation.bind_loaded_nozzle_count(&raw)?;
    project.apply_project_preset_refresh(raw, overrides, retained_thumbnails)
}

#[derive(Clone, Copy)]
pub(crate) enum ProjectInput<'a> {
    Bytes(&'a [u8]),
    ReplacementCliBytes {
        bytes: &'a [u8],
        arrange: crate::CliArrangeMode,
        allow_rotations: bool,
        align_to_y_axis: Option<bool>,
        plain_load: bool,
        transforms: &'a [CliSavedProjectTransform],
        ensure_on_bed: bool,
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
    SavedModel(&'a crate::Project),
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

impl<'a> ProjectInput<'a> {
    pub(crate) fn format(&self) -> crate::InputFormat {
        match self {
            Self::Bytes(bytes)
            | Self::ReplacementCliBytes { bytes, .. }
            | Self::SavedCliBytes { bytes, .. } => crate::InputFormat::detect(bytes),
            Self::Assembly(assembly) => assembly
                .archive()
                .map_or(crate::InputFormat::Unknown, |file| {
                    crate::InputFormat::detect(file.bytes)
                }),
            Self::SavedModel(..) | Self::ImportedThreeMf(..) => crate::InputFormat::ThreeMf,
            Self::Model(_)
            | Self::ImportedStl(_)
            | Self::ImportedObj(_)
            | Self::OptionStl { .. } => crate::InputFormat::Unknown,
        }
    }

    pub(crate) fn saved_cli_bytes<'c: 'a>(
        bytes: &'a [u8],
        context: &crate::SlicerContext<'c>,
        placement: Option<crate::slicer_context::CliLoadPlacement<'a>>,
        arrange: crate::CliArrangeMode,
    ) -> Self {
        Self::SavedCliBytes {
            bytes,
            placement,
            arrange,
            allow_rotations: context.cli_arrange_rotations,
            allow_multicolor_oneplate: context.cli_allow_multicolor_oneplate,
            align_to_y_axis: context.cli_align_to_y_axis,
            transforms: context.cli_saved_transforms(),
            ensure_on_bed: context.cli_ensure_on_bed(),
            skip_objects: context.cli_skip_objects,
            repetitions: context.cli_repetitions,
        }
    }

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
