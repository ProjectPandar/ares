use std::path::Path;

use ares_core::{CliPresetProject, ConfigOverrides, SlicerContext};

use super::PlateOptions;
use crate::failure::CliFailure;

pub(super) fn admit<'a>(
    args: &PlateOptions<'_>,
    input: &'a [u8],
    result_path: &Path,
    overrides: &ConfigOverrides,
    context: &SlicerContext<'_>,
) -> Result<CliPresetProject<'a>, CliFailure> {
    crate::slice_cache::check_load(args.load_slicedata)?;
    let map_err = |error| {
        CliFailure::positional_project_load_error(
            error,
            args.input,
            result_path,
            #[cfg(target_os = "linux")]
            args.report_plate,
        )
    };
    let mut admitted = CliPresetProject::open(input, args.allow_newer_file).map_err(map_err)?;
    #[cfg(target_os = "linux")]
    args.pipe.require_saved_project(&admitted)?;
    admitted.check_post_process(context).map_err(map_err)?;
    if args.repair {
        admitted.repair_volumes().map_err(map_err)?;
    }
    crate::failure::reject_technology_mismatch(&admitted, overrides, args.input, result_path)?;
    Ok(admitted)
}
