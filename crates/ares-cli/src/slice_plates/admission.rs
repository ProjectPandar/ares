use std::{path::Path, sync::Arc};

use ares_core::{CliPresetProject, ConfigOverrides, SliceError, SlicerContext};

use super::PlateOptions;
use crate::failure::CliFailure;

pub(super) fn admit(
    args: &mut PlateOptions<'_>,
    (input, preloaded): (Arc<Vec<u8>>, Option<CliPresetProject>),
    result_path: &Path,
    overrides: &ConfigOverrides,
    context: &SlicerContext<'_>,
) -> Result<CliPresetProject, CliFailure> {
    let map_err = |error| {
        CliFailure::positional_project_load_error(
            error,
            args.input,
            result_path,
            #[cfg(target_os = "linux")]
            args.report_plate,
        )
    };
    let mut admitted = match preloaded {
        Some(project) => project,
        None => {
            let filename = super::options::model_filename(args.input)?;
            CliPresetProject::open(input, args.allow_newer_file, filename).map_err(map_err)?
        }
    };
    if let Err(error) = admitted.check_post_process(context) {
        if matches!(error, SliceError::PostProcessNotSupported)
            && let Some(log) = args.diagnostics.as_deref_mut()
        {
            log.post_process_rejected(admitted.post_process_count());
        }
        return Err(map_err(error));
    }
    crate::failure::reject_technology_mismatch(&admitted, overrides, args.input, result_path)?;
    let uptodate = args.uptodate || args.replacement_refresh_settings.is_some();
    admitted
        .apply_uptodate_unmarked((
            uptodate,
            args.load_settings.is_some(),
            args.load_filaments.is_some(),
        ))
        .map_err(map_err)?;
    Ok(admitted)
}

pub(super) fn plate_vendors(
    args: &mut PlateOptions<'_>,
    settings: &ares_core::CliPlatesSettings<'_>,
    (source, admitted): (Option<&ares_core::UpwardMachineSource>, &CliPresetProject),
) {
    let original = source.or_else(|| admitted.upward_source().ok().flatten());
    let (uptodate, resources) = (
        args.uptodate || args.replacement_refresh_settings.is_some(),
        args.resources_dir,
    );
    if let Some(log) = args.diagnostics.as_deref_mut() {
        log.plate_vendors(original, settings, (uptodate, resources));
    }
}
