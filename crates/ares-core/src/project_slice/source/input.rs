use crate::{CliSavedProjectTransform, ConfigOverrides, profiles::RetainedConnectionFields};

pub(super) fn apply_saved_archive_catalog(
    project: &mut crate::Project,
    (catalog, skip_modified_gcodes, saved_cli): (Option<&crate::PresetCatalogHandle>, bool, bool),
    overrides: &ConfigOverrides,
    connection_fields: RetainedConnectionFields,
    preparation: &mut crate::options::flush_matrix::PreparationContext,
) -> Result<(), crate::SliceError> {
    // CLI::run collects the retained names only for BBL-family 3MFs.
    let embedded_only = saved_cli && !project.documents().bbl_family_3mf;
    if embedded_only && !overrides.is_empty() {
        preparation.bind_loaded_nozzle_count(&project.documents().project_settings_raw)?;
        project.apply_project_config(
            project.documents().project_settings_raw.clone(),
            overrides,
            false,
        )?;
    } else if !embedded_only && (saved_cli || catalog.is_some()) {
        apply_direct_catalog(
            project,
            (catalog, skip_modified_gcodes),
            overrides,
            connection_fields,
            preparation,
        )?;
    }
    Ok(())
}

pub(super) fn apply_direct_catalog(
    project: &mut crate::Project,
    (catalog, skip_modified_gcodes): (Option<&crate::PresetCatalogHandle>, bool),
    overrides: &ConfigOverrides,
    connection_fields: RetainedConnectionFields,
    preparation: &mut crate::options::flush_matrix::PreparationContext,
) -> Result<(), crate::SliceError> {
    let embedded = &project.documents().project_settings_raw;
    let (mut raw, retained_thumbnails) = match catalog {
        Some(catalog) => catalog.refresh_direct(embedded, skip_modified_gcodes)?,
        None => (embedded.clone(), false),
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
        allow_multicolor_oneplate: Option<bool>,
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
