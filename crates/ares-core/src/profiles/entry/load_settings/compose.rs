use crate::SliceError;

use super::{LoadSettingsSliceRequest, with_load_settings_source};

pub(crate) fn compose_project_for_model<T>(
    model: &crate::Project,
    request: LoadSettingsSliceRequest<'_>,
    body: impl FnOnce(crate::Project) -> Result<T, SliceError>,
) -> Result<T, SliceError> {
    // OrcaSlicer.cpp:1953–3495, the single preset merge of the slice route:
    // with_load_settings_source composes the presets, and loading the
    // profile project applies them to the merged model.
    let has_presets = !request.settings.is_empty() || !request.filaments.is_empty();
    with_load_settings_source(
        (crate::project_slice::ProjectInput::Model(model), &[], None),
        request,
        None,
        false,
        |source| {
            let project = if has_presets {
                crate::project_slice::load_profile_project_with_stages(&source)?
            } else {
                crate::project_slice::load_profile_project(&source)?
            };
            body(project)
        },
    )
}
