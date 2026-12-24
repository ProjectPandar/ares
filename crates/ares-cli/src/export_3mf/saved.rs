use std::path::Path;

use ares_core::{
    CliPlateFailure, CliPlateFailureKind, CliSavedSlicedProject, CliUpwardMachine, ConfigOverrides,
    LoadSettingsRequest, NativeRefreshPresets, SavedSlicedReplacement, SliceError, SlicedPlate,
    SlicerContext, UpwardMachineInput,
};

use crate::{CliFailure, PositionalWarnings, args::DirectSliceArgs};

pub(super) fn export(
    args: &mut DirectSliceArgs,
    (input, filename): (&[u8], &str),
    presets: LoadSettingsRequest<'_>,
    (warnings, version_report, export_before_slice): (&mut PositionalWarnings, &Path, bool),
    (upward_report, completed, overrides, pipe): (
        &mut Vec<String>,
        &mut Vec<(u32, SlicedPlate)>,
        &ConfigOverrides,
        &super::progress::Progress,
    ),
) -> Result<Result<Vec<u8>, SliceError>, CliFailure> {
    let mut project = match CliSavedSlicedProject::admit(input, args.allow_newer_file) {
        Ok(project) => project,
        Err(error) => return Ok(Err(error)),
    };
    if let Some(plate) = args.selection.filter(|&plate| plate > 0) {
        project
            .check_selected_import(plate as u32)
            .map_err(|error| {
                CliFailure::empty_selected_import(&args.inputs[0], version_report, error)
            })?;
    }
    if args.repair == Some(true)
        && let Err(error) = project.repair_volumes()
    {
        return Ok(Err(error));
    }
    warnings.record(&args.inputs[0], version_report, project.substitutions());
    let source = match project.take_upward_source() {
        Ok(source) => source,
        Err(error) => return Ok(Err(error)),
    };
    let replacements = !presets.settings.is_empty() || !presets.filaments.is_empty();
    let loaded_sources = replacements
        .then(|| {
            crate::preset_sources::sources_for_slice(
                args.datadir.as_deref(),
                (presets.settings, presets.filaments),
                Some(&mut args.diagnostics),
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
    let mut catalog = crate::project_presets::sliced_export_catalog(
        &resources,
        args.datadir.as_deref(),
        catalog_source,
    )?;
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
        (presets.settings, presets.filaments, loaded_sources.as_ref()),
        (refresh.as_ref(), catalog),
        Some(&resources),
    );
    let upward_input = || {
        refresh.as_ref().map_or(
            UpwardMachineInput::FetchOriginal(original.as_deref()),
            UpwardMachineInput::RetainedRefresh,
        )
    };
    *upward_report = match source.as_ref() {
        Some(source) => match source.select(upward_input()) {
            Ok(report) => report,
            Err(error) => return Ok(Err(error)),
        },
        None => Vec::new(),
    };
    let selection = args.selection.unwrap();
    if let Err(error) = project.validate_plate_selection(selection) {
        if let SliceError::InvalidPlateSelection { selection, total } = &error {
            args.diagnostics.invalid_plate_selection(*selection, *total);
        }
        return Ok(Err(error));
    }
    let pending =
        crate::settings_export::prepare(args, version_report, overrides, export_before_slice)?;
    let metadata = args.model_metadata();
    let upward = CliUpwardMachine {
        source,
        input: upward_input(),
        report: upward_report,
    };
    let strict_mode = args.strict_enabled();
    let diagnostics = std::cell::RefCell::new(&mut args.diagnostics);
    let log_gcode = |event: ares_core::GCodeDiagnostic<'_>| {
        diagnostics.borrow_mut().gcode_diagnostic(None, event)
    };
    let log_bed = |old, new| diagnostics.borrow_mut().bed_reduction(old, new);
    let context = SlicerContext::new(0)
        .with_normative_check(false)
        .with_no_check(args.no_check)
        .with_allow_mix_temp(args.allow_mix_temp)
        .with_cli_path_conflict_check()
        .with_cli_warning_admission(strict_mode)
        .with_cli_manual_filament_check()
        .with_cli_bed_reduction(&log_bed)
        .with_gcode_diagnostic(&log_gcode)
        .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic)
        .with_cli_arrange_mode(args.arrange.core_mode())
        .with_cli_arrange_rotations(args.arrange.allow_rotations)
        .with_cli_allow_multicolor_oneplate(args.arrange.allow_multicolor_oneplate)
        .with_cli_align_to_y_axis(args.arrange.align_to_y_axis)
        .with_cli_orient(args.orient == Some(1))
        .with_cli_saved_transforms(args.saved_transform.ordered())
        .with_enable_timelapse(args.enable_timelapse)
        .with_model_metadata(&metadata)
        .with_max_triangle_count(args.mtcpp.unwrap_or_default());
    #[cfg(target_os = "linux")]
    pipe.loading_finished();
    #[cfg(target_os = "linux")]
    if selection > 0 {
        pipe.select_saved_plate(selection as u32, 1);
    }
    #[cfg(target_os = "linux")]
    let mut progress = pipe.prepare_slice();
    #[cfg(target_os = "linux")]
    let context = crate::progress_pipe::with_callback(context, &mut progress);
    #[cfg(not(target_os = "linux"))]
    let _ = pipe;
    let output_name = std::cell::OnceCell::new();
    let context = if args.outputdir.as_ref().is_some_and(|dir| {
        dir.join(format!("plate_{}.gcode", selection.max(1)))
            .is_dir()
    }) {
        context.with_gcode_filename(filename, &output_name)
    } else {
        context
    };
    let result = project.export_with_report(
        (filename, args.min_save),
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
        (selection, context, completed, overrides),
        |id, bytes, plate| {
            super::archive::publish_plate(
                (
                    args.outputdir.as_deref(),
                    output_name.get(),
                    &mut diagnostics.borrow_mut(),
                ),
                (id, bytes, plate),
                (args.no_check, strict_mode),
            )
        },
    );
    let diagnostics = diagnostics.into_inner();
    let CliPlateFailure {
        kind,
        plate,
        report,
    } = match result {
        Ok(bytes) => {
            crate::settings_export::finish(pending)?;
            #[cfg(target_os = "linux")]
            pipe.plate_finished();
            return Ok(Ok(bytes));
        }
        Err(failure) => failure,
    };
    let CliPlateFailureKind::Slice(error) = kind else {
        return Err(CliFailure::invalid_slice_selection(
            #[cfg(target_os = "linux")]
            version_report,
        ));
    };
    if matches!(
        *error,
        SliceError::InvalidInput(_) | SliceError::UnsupportedProjectFeature(_)
    ) {
        return Ok(Err(*error));
    }
    Err(crate::failure::plate::plate_failure(
        *error,
        version_report,
        (plate, *report, std::mem::take(completed)),
        (diagnostics, args.outputdir.as_deref(), output_name.get()),
        (args.no_check, strict_mode),
    )
    .with_upward_report(std::mem::take(upward_report)))
}
