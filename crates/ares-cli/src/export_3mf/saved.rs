use std::path::Path;

use ares_core::{
    CliPlateFailure, CliPlateFailureKind, CliSavedSlicedProject, CliUpwardMachine, ConfigOverrides,
    LoadSettingsRequest, NativeRefreshPresets, SavedSlicedReplacement, SliceError, SlicedPlate,
    SlicerContext, UpwardMachineInput,
};

use crate::{CliFailure, PositionalWarnings, args::DirectSliceArgs};

fn saved_input(args: &DirectSliceArgs) -> bool {
    let [input] = args.inputs.as_slice() else {
        return false;
    };
    input
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
        && args.orient.is_none()
        && !args.arrange.requested()
        && !args.uptodate
}

pub(super) fn admits_zero(args: &DirectSliceArgs) -> bool {
    args.selection == Some(0) && saved_input(args)
}

pub(super) fn can_replace(args: &DirectSliceArgs) -> bool {
    let selector = match args.selection {
        Some(1) => !args.min_save,
        Some(0) => true,
        _ => false,
    };
    selector && saved_input(args)
}

pub(super) fn can_publish(args: &DirectSliceArgs) -> bool {
    (can_replace(args) || matches!(args.selection, Some(plate) if !(0..=1).contains(&plate)))
        && saved_input(args)
        && args
            .outputdir
            .as_ref()
            .is_some_and(|dir| !dir.as_os_str().is_empty())
}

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
    if !project.has_single_saved_plate() {
        if args.selection == Some(0) && (args.min_save || args.load_settings.is_some()) {
            return Err(super::unsupported_option(version_report, "--slice"));
        }
        if args.outputdir.is_some() && args.selection != Some(1) {
            return Err(super::unsupported_option(version_report, "--outputdir"));
        }
        if args.load_filaments.is_some() {
            return Err(super::unsupported_option(
                version_report,
                "--load-filaments",
            ));
        }
    }
    let selected = args.selection == Some(1)
        && !args.min_save
        && !args.uptodate
        && presets.settings.is_empty()
        && presets.filaments.is_empty();
    if args.selection == Some(1) {
        project.check_selected_import(1).map_err(|error| {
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
    let explicit_bbl =
        replacements && project.is_bbl_family_3mf() && !args.uptodate && source.is_some();
    let refresh = if explicit_bbl {
        let request = crate::settings_export::saved_export(args, version_report, overrides);
        crate::native_refresh::load_for_explicit_saved(&request, source.as_ref(), &presets)?
    } else {
        source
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
            .transpose()?
    };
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
        .with_cli_bed_reduction(&log_bed)
        .with_gcode_diagnostic(&log_gcode)
        .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic)
        .with_cli_arrange_mode(args.arrange.core_mode())
        .with_cli_arrange_rotations(args.arrange.allow_rotations)
        .with_cli_align_to_y_axis(args.arrange.align_to_y_axis)
        .with_model_metadata(&metadata)
        .with_no_check(args.no_check)
        .with_cli_warning_admission(strict_mode)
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
    if selected && project.has_single_saved_plate() {
        let context = context
            .with_cli_manual_filament_check()
            .with_no_check(args.no_check)
            .with_cli_path_conflict_check()
            .with_cli_warning_admission(strict_mode);
        let mut plate = SlicedPlate::default();
        let loose = args.outputdir.as_ref().map(|dir| dir.join("plate_1.gcode"));
        let output_name = std::cell::OnceCell::new();
        let context = if loose.as_ref().is_some_and(|path| path.is_dir()) {
            context.with_gcode_filename(filename, &output_name)
        } else {
            context
        };
        let result = project.export_single_plate_with_gcode(
            filename,
            (catalog, upward),
            (context, &mut plate, overrides),
            |bytes, plate| match &loose {
                Some(path) => crate::gcode_file_sink::write_loose_gcode(
                    output_name.get(),
                    path,
                    bytes,
                    plate,
                    &mut diagnostics.borrow_mut(),
                ),
                None => Ok(()),
            },
        );
        let diagnostics = diagnostics.into_inner();
        if matches!(result, Ok(_) | Err(SliceError::SlicingWarningsRejected)) {
            crate::failure::slicing::check_direct(
                (diagnostics, args.no_check, strict_mode),
                #[cfg(target_os = "linux")]
                version_report,
                (1, &plate),
                upward_report,
            )?;
        }
        let error = match result {
            Ok(bytes) => {
                completed.push((1, plate));
                crate::settings_export::finish(pending)?;
                #[cfg(target_os = "linux")]
                pipe.plate_finished();
                return Ok(Ok(bytes));
            }
            Err(error) => error,
        };
        if !matches!(
            error,
            SliceError::GcodePathConflict(_)
                | SliceError::NoSuitableObjects(_)
                | SliceError::EmptyVolumeBeforeApply
                | SliceError::PartlyOutside(_)
                | SliceError::NozzleManualAdmission
                | SliceError::Validate { .. }
                | SliceError::FilamentsDifferentTemperature { .. }
                | SliceError::SequentialPrintCollision { .. }
                | SliceError::LayeredPrintCollision { .. }
                | SliceError::EmptyFirstLayers { .. }
                | SliceError::Slicing { .. }
                | SliceError::WipeTowerOutsidePrintableArea { .. }
                | SliceError::FilamentHeadGrouping { .. }
                | SliceError::MixedFilamentInvalid { .. }
                | SliceError::CustomGCode { .. }
                | SliceError::TriangleCountExceedsLimit { .. }
                | SliceError::ToolpathOutsidePrintableArea { .. }
        ) {
            return Ok(Err(error));
        }
        #[cfg(target_os = "linux")]
        let custom = matches!(error, SliceError::CustomGCode { .. });
        let (failure_output, failure_directory) =
            if matches!(error, SliceError::ToolpathOutsidePrintableArea { .. }) {
                (
                    loose.as_deref().unwrap_or(version_report),
                    args.outputdir.as_deref(),
                )
            } else {
                (version_report, None)
            };
        let failure = crate::failure::slicing::selected_failure(
            error,
            failure_output,
            (1, &plate),
            (diagnostics, failure_directory, args.no_check),
            (output_name.get(), true),
        )
        .with_upward_report(std::mem::take(upward_report));
        // Only a template exception occurs after the warning pass here (OrcaSlicer.cpp:7178–7193).
        #[cfg(target_os = "linux")]
        let failure = if custom {
            failure.with_slicing_warnings(1, plate.warnings)
        } else {
            failure
        };
        return Err(failure);
    }
    let loose = args.outputdir.as_ref().map(|dir| dir.join("plate_1.gcode"));
    let output_name = std::cell::OnceCell::new();
    let context = if loose.as_ref().is_some_and(|path| path.is_dir()) {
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
                    resources_root: None,
                    loaded_sources: loaded_sources.as_ref(),
                    ..presets
                },
                uptodate: args.uptodate,
            }),
            upward,
        ),
        (selection, context, completed, overrides),
        |bytes, plate| match &loose {
            Some(path) => {
                let result = crate::gcode_file_sink::write_loose_gcode(
                    output_name.get(),
                    path,
                    bytes,
                    plate,
                    &mut diagnostics.borrow_mut(),
                );
                result.inspect_err(|error| {
                    diagnostics.borrow_mut().project_slice_error(None, 1, error);
                })
            }
            None => Ok(()),
        },
    );
    let diagnostics = diagnostics.into_inner();
    let exported = match result {
        Ok(bytes) => {
            crate::settings_export::finish(pending)?;
            #[cfg(target_os = "linux")]
            pipe.plate_finished();
            return Ok(Ok(bytes));
        }
        Err(failure) => failure,
    };
    let CliPlateFailure {
        kind,
        plate,
        report,
    } = exported;
    let CliPlateFailureKind::Slice(error) = kind else {
        return Err(CliFailure::invalid_slice_selection(
            #[cfg(target_os = "linux")]
            version_report,
        ));
    };
    let error = *error;
    if matches!(error, SliceError::SlicingWarningsRejected) {
        crate::failure::slicing::check_direct(
            (diagnostics, args.no_check, strict_mode),
            #[cfg(target_os = "linux")]
            version_report,
            (plate, &report),
            upward_report,
        )?;
    }
    if !matches!(error, SliceError::TriangleCountExceedsLimit { .. }) {
        return Ok(Err(error));
    }
    diagnostics.project_slice_error(None, plate, &error);
    let failure = crate::failure::slicing::all_plates_failure(
        error,
        version_report,
        #[cfg(target_os = "linux")]
        plate,
        args.no_check,
    )
    .with_upward_report(std::mem::take(upward_report));
    #[cfg(target_os = "linux")]
    let failure = failure.with_plate_batch(plate, *report, std::mem::take(completed));
    #[cfg(not(target_os = "linux"))]
    let _ = report;
    Err(failure)
}
