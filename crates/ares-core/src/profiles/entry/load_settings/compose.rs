use crate::{SliceError, options::flush_matrix::PreparationContext};

use super::{LoadSettingsSliceRequest, with_load_settings_source};

pub(crate) fn compose_project_for_model<T>(
    model: &crate::Project,
    request: LoadSettingsSliceRequest<'_>,
    body: impl FnOnce(crate::Project) -> Result<T, SliceError>,
) -> Result<T, SliceError> {
    compose_project_for_model_with_preparation(model, request, |project, _| body(project))
}

pub(crate) fn compose_project_for_model_with_preparation<T>(
    model: &crate::Project,
    request: LoadSettingsSliceRequest<'_>,
    body: impl FnOnce(crate::Project, PreparationContext) -> Result<T, SliceError>,
) -> Result<T, SliceError> {
    // OrcaSlicer.cpp:1953–3495, the single preset merge of the slice route:
    // with_load_settings_source composes the presets, and loading the
    // profile project applies them to the merged model.
    let has_presets = !request.settings.is_empty() || !request.filaments.is_empty();
    with_load_settings_source(
        (
            crate::project_slice::ProjectInput::Model(model, 1),
            &[],
            None,
        ),
        request,
        None,
        false,
        |source| {
            let (project, preparation) = if has_presets {
                crate::project_slice::load_profile_project_with_stages_and_preparation(&source)?
            } else {
                let project = crate::project_slice::load_profile_project(&source)?;
                (
                    project,
                    PreparationContext::without_saved_project(source.overrides),
                )
            };
            body(project, preparation)
        },
    )
}

pub(crate) fn compose_saved_project_with_preparation<T>(
    model: &crate::Project,
    request: LoadSettingsSliceRequest<'_>,
    refresh: Option<crate::profiles::ProjectPresetRefresh<'_>>,
    body: impl FnOnce(crate::Project, PreparationContext) -> Result<T, SliceError>,
) -> Result<T, SliceError> {
    let has_presets = !request.settings.is_empty() || !request.filaments.is_empty();
    with_load_settings_source(
        (
            crate::project_slice::ProjectInput::SavedModel(model),
            &[],
            Some(&model.documents().project_settings_raw),
        ),
        request,
        refresh,
        false,
        |source| {
            let (project, preparation) = if has_presets {
                crate::project_slice::load_profile_project_with_stages_and_preparation(&source)?
            } else {
                let project = crate::project_slice::load_profile_project(&source)?;
                (
                    project,
                    PreparationContext::without_saved_project(source.overrides),
                )
            };
            body(project, preparation)
        },
    )
}

pub(crate) fn compose_export_project_with_preparation<T>(
    saved_first: bool,
    model: &crate::Project,
    request: LoadSettingsSliceRequest<'_>,
    refresh: Option<crate::profiles::ProjectPresetRefresh<'_>>,
    body: impl FnOnce(crate::Project, PreparationContext) -> Result<T, SliceError>,
) -> Result<T, SliceError> {
    if saved_first {
        compose_saved_project_with_preparation(model, request, refresh, body)
    } else {
        compose_project_for_model_with_preparation(model, request, body)
    }
}

pub(super) fn export_cli_stl_settings_project(
    source: &crate::project_slice::ProjectSource<'_>,
    has_presets: bool,
    arrange: (bool, Option<bool>),
    fit_tower: bool,
    uptodate: bool,
) -> Result<Vec<u8>, SliceError> {
    let profile = source.profile.expect("loaded settings profile");
    let (project, preparation, _) = crate::project_slice::load_and_place_with_preparation(
        source,
        profile,
        None,
        None,
        ((source.orient, false), (arrange.0, arrange.1, false, None)),
    )?;
    let project = if profile.placement == crate::profiles::Placement::Arrange
        && matches!(source.input, crate::project_slice::ProjectInput::Model(..))
    {
        crate::plater::arrange_cli_stl_with_options(
            project,
            crate::project::assembly::AssemblyArrangeOptions {
                allow_rotations: arrange.0,
                align_to_y_axis: arrange.1,
                ..Default::default()
            },
        )?
        .0
    } else {
        project
    };
    if has_presets {
        crate::project_slice::run_preset_stages(
            &project,
            profile,
            source.overrides,
            source.input.has_embedded_3mf(),
        )?;
    }
    let project = if fit_tower {
        crate::plater::fit_slice_wipe_tower(project, None, Some((&preparation, source.overrides)))?
    } else {
        project
    };
    project.settings().validate_loaded_config(
        &project.documents().project_settings_raw,
        source.validate_print,
    )?;
    let mut raw = project.documents().project_settings_raw.clone();
    if uptodate {
        raw.resize_refreshed_self_index(project.cli_filament_count());
    }
    let mut settings = project.settings().clone();
    crate::options::flush_matrix::prepare_stl_settings_export(
        &mut settings,
        &mut raw,
        &preparation,
        source.overrides,
    )?;
    crate::project::export_loaded_settings(raw, project.cli_filament_count())
}

pub(super) fn export_stl_settings_project(
    source: &crate::project_slice::ProjectSource<'_>,
    has_presets: bool,
    fit_tower: bool,
) -> Result<Vec<u8>, SliceError> {
    let (project, preparation) = if has_presets {
        crate::project_slice::load_profile_project_with_stages_and_preparation(source)?
    } else {
        let project = crate::project_slice::load_profile_project(source)?;
        (
            project,
            PreparationContext::without_saved_project(source.overrides),
        )
    };
    let project = if fit_tower {
        crate::plater::fit_slice_wipe_tower(project, None, Some((&preparation, source.overrides)))?
    } else {
        project
    };
    project.settings().validate_loaded_config(
        &project.documents().project_settings_raw,
        source.validate_print,
    )?;
    let mut raw = project.documents().project_settings_raw.clone();
    let mut settings = project.settings().clone();
    // OrcaSlicer.cpp:3857-4023 computes the flush values before the action loop.
    crate::options::flush_matrix::prepare_stl_settings_export(
        &mut settings,
        &mut raw,
        &preparation,
        source.overrides,
    )?;
    crate::project::export_loaded_settings(raw, project.cli_filament_count())
}
