use std::path::Path;

use ares_core::{
    CliSavedSlicedProject, CliUpwardMachine, ConfigOverrides, LoadSettingsRequest,
    NativeRefreshPresets, SavedSlicedReplacement, SliceError, SlicedPlate, SlicerContext,
    UpwardMachineInput,
};

use crate::{CliFailure, PositionalWarnings, args::DirectSliceArgs};

pub(super) fn can_publish(args: &DirectSliceArgs, basename: bool) -> bool {
    let [input] = args.inputs.as_slice() else {
        return false;
    };
    basename
        && input
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
        && args.selection == Some(1)
        && args
            .outputdir
            .as_ref()
            .is_some_and(|dir| !dir.as_os_str().is_empty())
        && args.load_settings.is_none()
        && args.load_filaments.is_none()
        && args.orient.is_none()
        && !args.arrange.requested()
        && !args.min_save
        && !args.uptodate
}

pub(super) fn export(
    args: &mut DirectSliceArgs,
    (input, filename): (&[u8], &str),
    presets: LoadSettingsRequest<'_>,
    (warnings, version_report): (&mut PositionalWarnings, &Path),
    (upward_report, completed, overrides): (
        &mut Vec<String>,
        &mut Vec<(u32, SlicedPlate)>,
        &ConfigOverrides,
    ),
) -> Result<Result<Vec<u8>, SliceError>, CliFailure> {
    let mut project = match CliSavedSlicedProject::admit(input, args.allow_newer_file) {
        Ok(project) => project,
        Err(error) => return Ok(Err(error)),
    };
    if args.outputdir.is_some() && !project.has_single_saved_plate() {
        return Err(super::unsupported_option(version_report, "--outputdir"));
    }
    if let Err(error) = project.check_post_process() {
        return Ok(Err(error));
    }
    warnings.record(&args.inputs[0], version_report, project.substitutions());
    let source = match project.take_upward_source() {
        Ok(source) => source,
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
    args.diagnostics.project_vendors(
        source.as_ref(),
        (presets.settings, presets.filaments),
        (refresh.as_ref(), catalog),
        Some(&resources),
    );
    let metadata = args.model_metadata();
    let upward = CliUpwardMachine {
        source,
        input: refresh.as_ref().map_or(
            UpwardMachineInput::FetchOriginal(original.as_deref()),
            UpwardMachineInput::RetainedRefresh,
        ),
        report: upward_report,
    };
    let diagnostics = std::cell::RefCell::new(&mut args.diagnostics);
    let log_gcode = |event: ares_core::GCodeDiagnostic<'_>| {
        diagnostics.borrow_mut().gcode_diagnostic(None, event)
    };
    let context = SlicerContext::new(0)
        .with_gcode_diagnostic(&log_gcode)
        .with_cli_arrange_mode(args.arrange.core_mode())
        .with_cli_arrange_rotations(args.arrange.allow_rotations)
        .with_cli_align_to_y_axis(args.arrange.align_to_y_axis)
        .with_model_metadata(&metadata);
    if let Some(dir) = &args.outputdir {
        let path = dir.join("plate_1.gcode");
        return Ok(project.export_single_plate_with_gcode(
            filename,
            (catalog, upward),
            (context, completed, overrides),
            |bytes, plate| super::write_loose_gcode(&path, bytes, plate),
        ));
    }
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
            upward,
        ),
        (args.selection.unwrap(), context, completed, overrides),
    ))
}
