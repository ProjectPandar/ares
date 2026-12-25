use std::{path::Path, sync::Arc};

use ares_core::{CliPresetProject, ConfigOverrides, SlicerContext};

use super::PlateOptions;
use crate::failure::CliFailure;

pub(super) fn admit(
    args: &PlateOptions<'_>,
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
    admitted.check_post_process(context).map_err(map_err)?;
    if args.repair {
        admitted.repair_volumes().map_err(map_err)?;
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
    (args, settings, repetitions): (
        &mut PlateOptions<'_>,
        &ares_core::CliPlatesSettings<'_>,
        i32,
    ),
    (source, admitted, output): (
        Option<&ares_core::UpwardMachineSource>,
        &CliPresetProject,
        &Path,
    ),
) -> Result<(), CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    let original = source.or_else(|| admitted.upward_source().ok().flatten());
    let resources = args.resources_dir;
    if let Some(log) = args.diagnostics.as_deref_mut() {
        log.plate_vendors(original, settings, resources);
        if args.uptodate && matches!(settings, ares_core::CliPlatesSettings::Embedded { .. }) {
            log.uptodate_missing_variants(true, true);
        }
        if repetitions > 1 {
            log.error(format_args!(
                "Invalid params: can not set repetitions when slice all."
            ));
        }
    }
    if repetitions > 1 {
        return Err(CliFailure::invalid_parameters(
            #[cfg(target_os = "linux")]
            output,
            String::new(),
        ));
    }
    Ok(())
}
