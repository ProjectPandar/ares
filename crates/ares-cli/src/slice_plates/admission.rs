use std::{path::Path, sync::Arc};

use ares_core::{CliPresetProject, ConfigOverrides, SlicerContext};

use super::PlateOptions;
use crate::failure::{CliFailure, mixed_filament_load_failure};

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
    crate::failure::reject_technology_mismatch(&admitted, overrides, args.input, result_path)?;
    let uptodate = args.uptodate || args.replacement_refresh_settings.is_some();
    admitted
        .apply_uptodate_unmarked((
            uptodate,
            args.load_settings.is_some(),
            args.load_filaments.is_some(),
        ))
        .map_err(map_err)?;
    if let Some(project) = admitted.project()
        && let Err(error) = project.validate_loaded_config()
    {
        let upward = crate::compatible_machine::project_upward(&admitted, None)?;
        return Err(crate::failure::slice_error_to_failure(
            error,
            result_path,
            #[cfg(target_os = "linux")]
            args.report_plate,
        )
        .with_upward_report(upward));
    }
    if let Err(error) = admitted.check_mixed_filament_load() {
        let upward = crate::compatible_machine::project_upward(&admitted, None)?;
        return Err(mixed_filament_load_failure(error, result_path, upward));
    }
    Ok(admitted)
}

pub(super) fn plate_vendors(
    (args, settings, repetitions): (
        &mut PlateOptions<'_>,
        &ares_core::CliPlatesSettings<'_>,
        i32,
    ),
    (source, admitted, upward_input, output): (
        Option<&ares_core::UpwardMachineSource>,
        &CliPresetProject,
        ares_core::UpwardMachineInput<'_>,
        &Path,
    ),
) -> Result<(), CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    let original = source.or_else(|| admitted.upward_source().ok().flatten());
    let (uptodate, resources) = (
        args.uptodate || args.replacement_refresh_settings.is_some(),
        args.resources_dir,
    );
    if let Some(log) = args.diagnostics.as_deref_mut() {
        log.plate_vendors(original, settings, (uptodate, resources));
        if repetitions > 1 {
            log.error(format_args!(
                "Invalid params: can not set repetitions when slice all."
            ));
        }
    }
    if repetitions > 1 {
        // OrcaSlicer.cpp:3005 populates `sliced_info.upward_machines` before
        // `:4945-4948` rejects `--repetitions > 1` on `--slice 0`.
        let upward = original
            .and_then(|source| source.select(upward_input).ok())
            .unwrap_or_default();
        return Err(CliFailure::invalid_parameters(
            #[cfg(target_os = "linux")]
            output,
            String::new(),
        )
        .with_upward_report(upward));
    }
    Ok(())
}
