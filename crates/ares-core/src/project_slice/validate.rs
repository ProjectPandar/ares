//! Validation-only entry sharing the slice's load/apply/validate preparation.

use super::ProjectSource;
use crate::{SliceError, SlicerContext, ValidationWarning};

use super::{profile_entry, state};

pub(crate) fn validate_source(
    mut source: ProjectSource<'_>,
    context: &mut SlicerContext<'_>,
) -> Result<Vec<ValidationWarning>, SliceError> {
    let cancel = context.cancel_token();
    cancel.check()?;
    let skip_modified_gcodes = context.skip_modified_gcodes();
    if let Some(profile) = source.profile.as_mut() {
        profile.enable_timelapse = context.enable_timelapse;
        profile.retained_refresh = profile
            .retained_refresh
            .map(|refresh| refresh.with_skip_modified_gcodes(skip_modified_gcodes));
    }
    source.refresh = source
        .refresh
        .map(|refresh| refresh.with_skip_modified_gcodes(skip_modified_gcodes));
    source.validate_post_process = source.validate_post_process && context.normative_check();
    source.allow_mix_temp = context.allow_mix_temp();
    source.max_triangle_count = context.max_triangle_count;
    source.sliced_plate = None;

    let applied = if let Some(profile) = source.profile {
        profile_entry::prepare_profile_plate(&mut source, profile, false, context, None)?
    } else {
        let cli_precheck = context.cli_precheck_enabled();
        let reuse_shared = context.reuses_shared_clone_geometry();
        state::prepare_project_plate(
            source,
            (false, reuse_shared, cli_precheck),
            &cancel,
            super::slicedata::load::SliceDataAccess {
                load: context.slicedata_load.as_mut(),
                fallback: context.cli_slicedata_fallback,
            },
            (None, None),
        )?
    };
    Ok(applied.validation_warnings().to_vec())
}
