//! Selected-profile project loading (`OrcaSlicer.cpp:1624-1640,4376-4392`).

use crate::{Project, SliceError};

use super::{ProjectSource, profile_entry};

/// Loads the project for a selected-profile request without slicing it.
pub(crate) fn load_profile_project(source: &ProjectSource<'_>) -> Result<Project, SliceError> {
    load_profile_project_with_preparation(source).map(|(project, _)| project)
}

fn load_profile_project_with_preparation(
    source: &ProjectSource<'_>,
) -> Result<
    (
        Project,
        Option<crate::options::flush_matrix::PreparationContext>,
    ),
    SliceError,
> {
    if let Some(refresh) = source.refresh {
        return source
            .input
            .load(
                source.overrides,
                Some(refresh),
                source.system_catalog,
                (
                    source.validate_post_process,
                    source.skip_modified_gcodes,
                    None,
                ),
            )
            .map(|(project, preparation)| (project, Some(preparation)));
    }
    let Some(profile) = source.profile else {
        return Err(SliceError::InvalidInput(
            "a selected profile is required".to_owned(),
        ));
    };
    profile_entry::load_with_profile_preparation(source, profile, None, None)
        .map(|(project, preparation)| (project, Some(preparation)))
}

/// Loads the project and runs the CLI's loaded-preset compatibility and
/// flush-preparation stages when a selected profile is present.
pub(crate) fn load_profile_project_with_stages(
    source: &ProjectSource<'_>,
) -> Result<Project, SliceError> {
    load_profile_project_with_stages_and_preparation(source).map(|(project, _)| project)
}

pub(crate) fn load_profile_project_with_stages_and_preparation(
    source: &ProjectSource<'_>,
) -> Result<
    (
        Project,
        Option<crate::options::flush_matrix::PreparationContext>,
    ),
    SliceError,
> {
    let (project, preparation) = load_profile_project_with_preparation(source)?;
    if let Some(profile) = source.profile {
        super::preset_stages::run(
            &project,
            profile,
            source.overrides,
            source.input.has_embedded_3mf(),
        )?;
    }
    Ok((project, preparation))
}
