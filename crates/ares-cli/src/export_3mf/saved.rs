use std::path::Path;

use ares_core::{
    CliSavedSlicedProject, CliUpwardMachine, ConfigOverrides, LoadSettingsRequest,
    NativeRefreshPresets, SavedSlicedReplacement, SliceError, SlicedPlate, SlicerContext,
    UpwardMachineInput,
};

use crate::{CliFailure, PositionalWarnings, args::DirectSliceArgs};

pub(super) fn export(
    args: &DirectSliceArgs,
    (input, filename): (&[u8], &str),
    presets: LoadSettingsRequest<'_>,
    (warnings, version_report): (&mut PositionalWarnings, &Path),
    (upward_report, completed, overrides): (
        &mut Vec<String>,
        &mut Vec<(u32, SlicedPlate)>,
        &ConfigOverrides,
    ),
) -> Result<Result<Vec<u8>, SliceError>, CliFailure> {
    let admitted =
        CliSavedSlicedProject::admit(input, args.allow_newer_file).and_then(|mut project| {
            project.check_post_process()?;
            warnings.record(&args.inputs[0], version_report, project.substitutions());
            Ok((project.take_upward_source()?, project))
        });
    let (source, project) = match admitted {
        Ok(admitted) => admitted,
        Err(error) => return Ok(Err(error)),
    };
    let replacements = !presets.settings.is_empty();
    let loaded_sources = replacements
        .then(|| {
            crate::preset_sources::sources_for_slice(
                args.datadir.as_deref(),
                presets.settings.iter().copied(),
                version_report,
                #[cfg(target_os = "linux")]
                1,
            )
        })
        .transpose()?;
    let resources = crate::installed_resources::resolve(None)?;
    let refresh = source
        .as_ref()
        .filter(|_| args.uptodate)
        .map(|source| {
            crate::native_refresh::load_for_project(
                crate::native_refresh::RefreshInputs {
                    datadir: args.datadir.as_deref(),
                    resources_dir: Some(&resources),
                    settings: args.uptodate_settings.as_deref(),
                    filaments: args.uptodate_filaments.as_deref(),
                    #[cfg(target_os = "linux")]
                    output: version_report,
                },
                source,
            )
        })
        .transpose()?;
    let catalog_source = source.as_ref().filter(|_| refresh.is_none());
    let original = crate::compatible_machine::read_machine_full(catalog_source, &resources)?;
    let mut catalog = crate::project_presets::sliced_export_catalog(&resources, catalog_source)?;
    // Without --uptodate, retained replacement kinds use the catalog and the saved dirty columns.
    let catalog_refresh =
        (replacements && catalog_source.is_some()).then(|| NativeRefreshPresets {
            system_catalog: catalog.take(),
            ..Default::default()
        });
    let catalog = catalog
        .as_ref()
        .or_else(|| catalog_refresh.as_ref()?.system_catalog.as_ref());
    let metadata = args.model_metadata();
    Ok(project.export_with_report(
        filename,
        args.min_save,
        (
            catalog,
            refresh.as_ref().or(catalog_refresh.as_ref()),
            replacements.then_some(SavedSlicedReplacement {
                presets: LoadSettingsRequest {
                    loaded_sources: loaded_sources.as_ref(),
                    ..presets
                },
                uptodate: args.uptodate,
            }),
            CliUpwardMachine {
                source,
                input: refresh.as_ref().map_or(
                    UpwardMachineInput::FetchOriginal(original.as_deref()),
                    UpwardMachineInput::RetainedRefresh,
                ),
                report: upward_report,
            },
        ),
        (
            args.selection.unwrap(),
            SlicerContext::new(0)
                .with_cli_arrange_mode(args.arrange.core_mode())
                .with_cli_arrange_rotations(args.arrange.allow_rotations)
                .with_cli_align_to_y_axis(args.arrange.align_to_y_axis)
                .with_model_metadata(&metadata),
            completed,
            overrides,
        ),
    ))
}
