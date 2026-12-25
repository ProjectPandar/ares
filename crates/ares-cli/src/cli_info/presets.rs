use std::path::Path;

use crate::{
    CliFailure,
    args::DirectSliceArgs,
    preset_sources::{ExportPresets, as_load_settings_files},
};

use super::project_load_failure;

pub(super) fn log_standalone_vendors(
    args: &mut DirectSliceArgs,
    source: Option<&ares_core::UpwardMachineSource>,
    #[cfg(target_os = "linux")] report: &Path,
) -> Result<(), CliFailure> {
    if args.inputs.len() == 1
        && let Some(source) = source
    {
        if args.uptodate {
            let refresh = crate::native_refresh::load_for_project(
                crate::native_refresh::RefreshInputs {
                    datadir: args.datadir.as_deref(),
                    resources_dir: None,
                    settings: args.uptodate_settings.as_deref(),
                    filaments: args.uptodate_filaments.as_deref(),
                    #[cfg(target_os = "linux")]
                    output: report,
                },
                source,
                Some(&mut args.diagnostics),
            )?;
            args.diagnostics.project_vendors(
                Some(source),
                (&[], &[], None),
                (Some(&refresh), None),
                None,
            );
            args.diagnostics.variant_misses(Some(&refresh));
        } else {
            args.diagnostics
                .project_vendors(Some(source), (&[], &[], None), (None, None), None);
        }
    } else if args.uptodate {
        args.diagnostics.uptodate_missing_variants(true, true);
    }
    Ok(())
}

pub(super) fn inspect_saved_with_presets(
    project: Box<ares_core::Project>,
    filename: &str,
    (presets, overrides): &(ExportPresets, ares_core::ConfigOverrides),
    (args, standalone, report): (&mut DirectSliceArgs, bool, &Path),
) -> Result<Box<ares_core::Project>, CliFailure> {
    let settings = as_load_settings_files(&presets.settings);
    let filaments = as_load_settings_files(&presets.filaments);
    let options = ares_core::CliInspectOptions {
        loaded_sources: Some(&presets.sources),
        transforms: args.saved_transform.ordered(),
        arrange: args.arrange.requested().then(|| args.arrange.core_mode()),
        allow_rotations: args.arrange.allow_rotations,
        align_to_y_axis: args.arrange.align_to_y_axis,
        orient: args.effective_orient(),
        ensure_on_bed: args.ensure_on_bed == Some(true),
        repair: args.repair == Some(true),
        preloaded: None,
        clone_objects: &args.clone_objects,
        load_filament_ids: &args.load_filament_ids,
    };
    let mut inspected = ares_core::load_cli_inspect_project_from_models(
        vec![ares_core::CliModel::Saved(project)],
        &[filename],
        (&settings, &filaments),
        overrides,
        options,
    )
    .map_err(|error| project_load_failure(error, &mut args.diagnostics, report))?;
    if standalone && let Some((old, new)) = inspected.take_pending_bed_reduction() {
        args.diagnostics.bed_reduction(old, new);
    }
    Ok(Box::new(inspected))
}
