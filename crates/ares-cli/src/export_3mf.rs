use std::path::Path;

use crate::{
    CliFailure,
    args::DirectSliceArgs,
    native_refresh::load_for_saved_export,
    preset_sources::{ExportPresets, as_load_settings_files, take_cli_config_overrides},
    settings_export::saved_export,
};

mod archive;
mod model;
mod options;
mod plain;
mod preflight;
mod progress;
mod saved;
mod stl;

use model::version_report;
use options::unsupported_option;
use preflight::read_models_ordered;
#[cfg(target_os = "linux")]
use preflight::write_success_report;

pub(super) async fn run_direct(
    args: &mut DirectSliceArgs,
    output: &Path,
    warnings: &mut crate::PositionalWarnings,
    export_before_slice: bool,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    let pipe = progress::start(args);
    let output = archive::destination(output, args.outputdir.as_deref());
    crate::settings_export::reject_export_stdout_conflicts(args, &output)?;
    let stl = args.inputs.iter().all(|path| {
        path.extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("stl"))
    });
    let sliced = args.selection.is_some();
    let single_stl = stl && args.inputs.len() == 1;
    let stl_unsliced = single_stl && args.selection.is_some_and(|plate| plate > 1);
    let stl_invalid = single_stl && args.selection.is_some_and(|plate| plate < 0);
    let stl_selected = stl_unsliced || stl_invalid;
    let unsliced = !sliced || stl_unsliced;
    let explicit_presets = args.load_settings.is_some() && args.load_filaments.is_some();
    let arranged_stl =
        stl && args.inputs.len() > 1 && args.selection == Some(0) && args.arrange.forced();
    let stl_slice_route = single_stl && matches!(args.selection, Some(0 | 1));
    let publish_stl_gcode = (stl_slice_route || arranged_stl) && explicit_presets;
    let loose_gcode = stl::loose_gcode(args, publish_stl_gcode);
    let plain_input = plain::candidate(args);
    let saved_zero = !stl && !plain_input && saved::admits_zero(args);
    let supports_min_save = sliced && (!stl || (publish_stl_gcode && args.outputdir.is_some()));
    let placement = if args.arrange.disabled() {
        ares_core::Placement::None
    } else {
        ares_core::Placement::Arrange
    };
    let refresh_default_filament = args.uptodate
        && args
            .load_filaments
            .as_deref()
            .unwrap_or_default()
            .is_empty();
    let orient_stl = args.orient == Some(1) && stl && unsliced && !refresh_default_filament;
    let orient_saved = args.orient == Some(1) && !stl && !sliced && args.inputs.len() == 1;
    let arrange_saved = args.arrange.forced() && !stl && !sliced && args.inputs.len() == 1;
    args.diagnostics.startup_version();
    let unsupported = [
        (
            args.selection.is_some_and(|plate| {
                if stl {
                    !single_stl && plate != 0 && plate != 1
                } else {
                    plate != 1
                        && !saved_zero
                        && (args.min_save || args.load_settings.is_some())
                        && !plain_input
                }
            }),
            "--slice",
        ),
        (
            sliced
                && args.outputdir.is_some()
                && !(stl_slice_route || arranged_stl || (stl_selected && explicit_presets))
                && !plain_input
                && !saved::can_publish(args),
            "--outputdir",
        ),
        (
            sliced
                && !stl
                && args.load_filaments.is_some()
                && !plain_input
                && !saved::can_replace(args),
            "--load-filaments",
        ),
        (
            !stl && !sliced && args.arrange.forced() && !arrange_saved,
            "--arrange",
        ),
        (!stl && args.convert_unit, "--convert-unit"),
        (
            args.orient.is_some_and(|value| value != 0)
                && !orient_stl
                && !orient_saved
                && !plain_input,
            "--orient",
        ),
        (args.min_save && !supports_min_save, "--min-save"),
        (args.load_defaultfila, "--load-defaultfila"),
        (args.enable_timelapse, "--enable-timelapse"),
        (args.export_statistics, "--export-statistics"),
    ];
    let version_report = version_report(args);
    let input_paths = args.inputs.clone();
    let models = read_models_ordered(
        &input_paths,
        (
            args.allow_newer_file,
            stl,
            sliced,
            plain_input,
            admission.is_open(),
        ),
        (&output, &version_report),
    )?;
    let technology = crate::failure::technology_without_presets(args, &output);
    options::reject_unsupported(&output, &unsupported)?;
    let failed = |detail| CliFailure::project_export(&output, false, detail);
    if args.inputs.len() != 1 && !arranged_stl {
        return Err(failed(
            "3MF export requires exactly one input model".to_owned(),
        ));
    }
    if let [(input, filename)] = models.as_slice()
        && !sliced
        && Path::new(filename)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
    {
        crate::check_positional_project_version(input, args.allow_newer_file, &version_report)?;
    }
    let import_error = |error, inputs: &[std::path::PathBuf]| {
        CliFailure::import_or_export_error(
            error,
            inputs,
            &output,
            #[cfg(target_os = "linux")]
            &version_report,
        )
    };
    let mut upward_report = Vec::new();
    let unsliced_project = if !stl && !sliced {
        let (input, filename) = &models[0];
        let project = ares_core::CliUnsliced3mf::admit(input, filename)
            .map_err(|error| import_error(error, &args.inputs))?;
        warnings.record(&args.inputs[0], &version_report, project.substitutions());
        Some(project.with_volume_repair(args.repair == Some(true)))
    } else {
        None
    };
    let files = if stl {
        ExportPresets::load_stl(args, &version_report)?
    } else {
        ExportPresets::load(
            args.datadir.as_deref(),
            args.load_settings.as_deref().unwrap_or_default(),
            args.load_filaments.as_deref().unwrap_or_default(),
            &version_report,
            Some(&mut args.diagnostics),
        )?
    };
    let overrides = take_cli_config_overrides(args)?;
    let settings = as_load_settings_files(&files.settings);
    let filaments = as_load_settings_files(&files.filaments);
    let presets = files.request(&settings, &filaments, &overrides);
    let mut sliced_plate = ares_core::SlicedPlate::default();
    let mut completed = Vec::new();
    let archive = if plain_input {
        let (bytes, filename) = models.into_iter().next().unwrap();
        let filename = filename.to_owned();
        plain::export(
            args,
            (bytes, &filename, admission.take()),
            presets,
            (&overrides, &mut sliced_plate),
            &version_report,
        )?
    } else if stl {
        let catalog = if sliced && !stl_selected {
            let resources = crate::installed_resources::resolve(None)?;
            crate::project_presets::sliced_export_catalog(&resources, None, None)?
        } else {
            None
        };
        if let Some(message) = args.saved_transform.take_ground_error() {
            return Err(crate::direct_stl::ground::parse_failure_logged(
                message,
                &version_report,
                &mut args.diagnostics,
            ));
        }
        let filename = models[0].1;
        let metadata = args.model_metadata();
        match stl::import_models(models, args.convert_unit, args.saved_transform.ordered()) {
            Ok(imported) => {
                technology?;
                stl::export_stl(
                    (filename, imported, args.repair == Some(true)),
                    (presets, &overrides),
                    (
                        args.selection,
                        placement,
                        orient_stl,
                        &args.arrange,
                        args.uptodate,
                    ),
                    (
                        &mut sliced_plate,
                        &mut completed,
                        loose_gcode.as_deref(),
                        &mut args.diagnostics,
                    ),
                    (args.min_save, catalog.as_ref(), &metadata),
                )
                .await
            }
            Err(error) => Err(error),
        }
    } else if let Some(project) = unsliced_project {
        let pending = crate::settings_export::prepare(args, &version_report, &overrides, true)?;
        crate::settings_export::finish(pending)?;
        let source = project
            .upward_source()
            .map_err(|error| failed(error.to_string()))?;
        let request = saved_export(args, &version_report, &overrides);
        let explicit_bbl = project.is_bbl_family_3mf()
            && !args.uptodate
            && (!presets.settings.is_empty() || !presets.filaments.is_empty());
        let (refresh, catalog) = if explicit_bbl {
            (
                crate::native_refresh::load_for_explicit_saved(&request, source, &presets)?,
                None,
            )
        } else {
            load_for_saved_export(&request, source, &presets)?
        };
        upward_report = crate::compatible_machine::export_upward(source, refresh.as_ref())?;
        args.diagnostics.project_vendors(
            source,
            (presets.settings, presets.filaments, presets.loaded_sources),
            (refresh.as_ref(), catalog.as_ref()),
            None,
        );
        project.export_with_refresh_and_overrides(
            (presets, &overrides),
            refresh.as_ref(),
            catalog.as_ref(),
            (
                args.uptodate,
                args.project_actions.skip_modified_gcodes,
                orient_saved,
                (
                    arrange_saved,
                    args.arrange.disabled(),
                    args.arrange.allow_rotations,
                    args.arrange.allow_multicolor_oneplate,
                ),
            ),
        )
    } else {
        let (bytes, filename) = models.into_iter().next().unwrap();
        let filename = filename.to_owned();
        saved::export(
            args,
            (&bytes, &filename),
            presets,
            (warnings, &version_report, export_before_slice),
            (&mut upward_report, &mut completed, &overrides, &pipe),
        )?
    }
    .map_err(|err| {
        use ares_core::SliceError;
        let slice_failure = |error, output: &Path, _plate_index: u32| {
            crate::failure::slice_error_to_failure(
                error,
                output,
                #[cfg(target_os = "linux")]
                _plate_index,
            )
        };
        match err {
            SliceError::EmptyVolumeAfterUnrotatedArrange { .. }
            | SliceError::EmptyVolumeBeforeApply
            | SliceError::NoSuitableObjects(_)
                if sliced && ((stl && !stl_selected) || saved_zero) =>
            {
                slice_failure(err, &output, u32::from(!stl))
            }
            SliceError::MissingProjectPlate(_) | SliceError::InvalidPlateSelection { .. } => {
                slice_failure(err, &output, 0)
                    .with_upward_report(std::mem::take(&mut upward_report))
            }
            SliceError::Slicing { .. } | SliceError::WipeTowerOutsidePrintableArea { .. }
                if args.outputdir.is_some() && (plain_input || publish_stl_gcode) =>
            {
                slice_failure(err, &output, 0)
            }
            SliceError::Validate { .. } => crate::failure::slice_error_to_failure_staged(
                err,
                &output,
                #[cfg(target_os = "linux")]
                1,
            ),
            SliceError::ToolpathOutsidePrintableArea { .. } => {
                stl::retained_gcode_failure(err, loose_gcode.as_deref(), &version_report)
            }
            SliceError::InvalidValuesInProject(_) if unsliced => slice_failure(err, &output, 0),
            SliceError::InvalidValuesInProject(_) if sliced && !stl => {
                slice_failure(err, &output, 0)
                    .with_upward_report(std::mem::take(&mut upward_report))
            }
            SliceError::InvalidPrinterTechnology => slice_failure(err, &output, 0),
            SliceError::PresetFileNotFound { .. } => slice_failure(err, &output, 0),
            SliceError::ProcessNotCompatible => {
                args.diagnostics.process_not_compatible();
                slice_failure(err, &output, 0)
            }
            SliceError::FilamentSupportCount {
                support_count,
                palette_count,
            }
            | SliceError::FilamentSupportPaletteMismatch {
                support_count,
                palette_count,
            } => {
                args.diagnostics
                    .filament_support_palette_mismatch(support_count, palette_count);
                slice_failure(err, &output, 0)
            }
            SliceError::PresetAdmission(_)
            | SliceError::LoadedFilamentsExceedProject { .. }
            | SliceError::FileVersionNotSupported
            | SliceError::PostProcessNotSupported => crate::failure::slice_error_to_failure(
                err,
                &version_report,
                #[cfg(target_os = "linux")]
                0,
            ),
            SliceError::InvalidInput(detail)
                if detail == "unsupported 3MF export option --orient"
                    || detail == "unsupported 3MF export option --arrange" =>
            {
                CliFailure::project_export(&output, true, detail)
            }
            SliceError::GroundFacePointMiss => crate::direct_stl::ground::point_miss_failure(
                &version_report,
                Some(&mut args.diagnostics),
            ),
            other => import_error(other, &args.inputs),
        }
    })?;
    if !sliced || stl || plain_input {
        pipe.loading_finished();
    }
    pipe.export_milestones();
    if !archive::publish(&output, &archive, &mut args.diagnostics) {
        if sliced && !stl_selected && (plain_input || (stl && !arranged_stl)) {
            completed.push((1, sliced_plate));
        }
        return Err(
            archive::failure(&output, &version_report, completed).with_upward_report(upward_report)
        );
    }
    #[cfg(target_os = "linux")]
    write_success_report(
        args,
        &version_report,
        warnings,
        (stl, stl_unsliced, arranged_stl, plain_input),
        (&upward_report, sliced_plate, &completed),
    );
    pipe.finish_project();
    Ok(())
}
