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

pub(super) async fn run_direct(
    args: &mut DirectSliceArgs,
    output: &Path,
    warnings: &mut crate::PositionalWarnings,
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
    let stl_unsliced = stl && args.selection.is_some_and(|plate| plate > 1);
    let stl_invalid = single_stl && args.selection.is_some_and(|plate| plate < 0);
    let stl_selected = stl_unsliced || stl_invalid;
    let explicit_presets = args.load_settings.is_some() && args.load_filaments.is_some();
    let arranged_stl =
        stl && args.inputs.len() > 1 && args.selection == Some(0) && args.arrange.forced();
    let stl_multi_unsliced =
        stl && args.inputs.len() > 1 && args.selection.is_none_or(|plate| plate > 1);
    let plain_multi = !stl
        && args.inputs.len() > 1
        && args.inputs.iter().all(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
        });
    let plain_multi_unsliced = plain_multi && args.selection.is_none_or(|plate| plate > 1);
    let stl_slice_route = single_stl && matches!(args.selection, Some(0 | 1));
    let publish_stl_gcode = (stl_slice_route || arranged_stl) && explicit_presets;
    let loose_gcode = stl::loose_gcode(args, publish_stl_gcode);
    let placement = if args.arrange.disabled() {
        ares_core::Placement::None
    } else {
        ares_core::Placement::Arrange
    };
    let orient_stl = args.orient == Some(1) && stl;
    args.diagnostics.startup_version();
    let version_report = version_report(args);
    let input_paths = args.inputs.clone();
    let plain_candidate = plain::candidate(args);
    let models = read_models_ordered(
        &input_paths,
        (
            args.allow_newer_file,
            stl,
            sliced,
            plain_candidate,
            admission.is_open(),
        ),
        (&output, &version_report),
    )?;
    let technology = crate::failure::technology_without_presets(args, &output);
    if sliced && args.export_statistics {
        return Err(unsupported_option(&output, "--export-statistics"));
    }
    let failed = |detail| CliFailure::project_export(&output, false, detail);
    if args.inputs.len() != 1 && !arranged_stl && !stl_multi_unsliced && !plain_multi_unsliced {
        return Err(failed(
            "3MF export requires exactly one input model".to_owned(),
        ));
    }
    crate::preset_sources::apply_default_filament(
        &mut args.load_filaments,
        args.load_defaultfila,
        &version_report,
    )?;
    if let [(input, filename)] = models.as_slice()
        && !sliced
        && Path::new(filename)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
    {
        crate::check_positional_project_version(input, args.allow_newer_file, &version_report)?;
    }
    let import_error = |error, inputs: &[std::path::PathBuf]| {
        model::import_error(error, inputs, &output, &version_report)
    };
    let saved_input = !stl
        && models.len() == 1
        && Path::new(models[0].1)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
        && ares_core::is_saved_project_input(&models[0].0, models[0].1);
    let plain_3mf = !stl
        && models.len() == 1
        && Path::new(models[0].1)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
        && !saved_input;
    if args.convert_unit && !stl && !(saved_input && matches!(args.selection, Some(0 | 1))) {
        return Err(unsupported_option(&output, "--convert-unit"));
    }
    if sliced && !stl && !saved_input && !plain_3mf && !plain_multi {
        return Err(failed(
            "--slice with --export-3mf supports 3MF and STL inputs, not OBJ".to_owned(),
        ));
    }
    let plain_range_unsliced = plain_3mf && args.selection.is_some_and(|plate| plate > 1);
    let unsliced_project_route = !stl && (!sliced || plain_range_unsliced || plain_multi_unsliced);
    let orient_saved = args.orient == Some(1) && unsliced_project_route;
    let arrange_saved =
        unsliced_project_route && saved::auto_arrange_saved(args, stl, sliced, &models);
    let unsliced_export = !sliced || stl_unsliced || plain_range_unsliced || plain_multi_unsliced;
    let plain_input = plain_3mf || plain_multi;
    let saved_zero = saved_input && args.selection == Some(0);
    let mut upward_report = Vec::new();
    let unsliced_project = if !stl
        && (!sliced || plain_range_unsliced || plain_multi_unsliced)
        && !models.is_empty()
    {
        if plain_multi {
            let refs: Vec<(&[u8], &str)> = models
                .iter()
                .map(|(input, filename)| (input.as_slice(), *filename))
                .collect();
            let project = ares_core::CliUnsliced3mf::admit_many(&refs)
                .map_err(|error| import_error(error, &args.inputs))?
                .with_min_save(args.min_save);
            warnings.record(&args.inputs[0], &version_report, project.substitutions());
            Some(project.with_volume_repair(args.repair == Some(true)))
        } else if models.len() == 1 {
            let (input, filename) = &models[0];
            let project = ares_core::CliUnsliced3mf::admit(input, filename)
                .map_err(|error| import_error(error, &args.inputs))?
                .with_min_save(args.min_save);
            warnings.record(&args.inputs[0], &version_report, project.substitutions());
            Some(project.with_volume_repair(args.repair == Some(true)))
        } else {
            None
        }
    } else {
        None
    };
    let files = if stl {
        ExportPresets::load_stl(args, &version_report, Some(&mut *warnings))?
    } else {
        let mut ctx = crate::preset_sources::PresetReadContext::new(
            &version_report,
            Some(&mut args.diagnostics),
            Some(&mut *warnings),
        );
        ExportPresets::load(
            args.datadir.as_deref(),
            args.load_settings.as_deref().unwrap_or_default(),
            args.load_filaments.as_deref().unwrap_or_default(),
            &mut ctx,
        )?
    };
    let overrides = take_cli_config_overrides(args)?;
    let settings = as_load_settings_files(&files.settings);
    let filaments = as_load_settings_files(&files.filaments);
    let presets = files.request(&settings, &filaments, &overrides);
    let mut sliced_plate = ares_core::SlicedPlate::default();
    let mut completed = Vec::new();
    let archive = if plain_3mf && sliced && !plain_range_unsliced {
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
        let pending = crate::settings_export::prepare(args, &version_report, &overrides)?;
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
            (warnings, &version_report),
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
            | SliceError::EmptySelectedPlate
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
            SliceError::InvalidValuesInProject(_) if unsliced_export => {
                slice_failure(err, &version_report, 0)
            }
            SliceError::InvalidValuesInProject(_) if sliced && !stl => {
                slice_failure(err, &version_report, 0)
                    .with_upward_report(std::mem::take(&mut upward_report))
            }
            SliceError::InvalidPrinterTechnology => slice_failure(err, &output, 0),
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
            | SliceError::FileVersionNotSupported
            | SliceError::PostProcessNotSupported
            | SliceError::UnsupportedPresetSource { .. } => crate::failure::slice_error_to_failure(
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
    model::finish_success(
        args,
        &version_report,
        warnings,
        (
            stl,
            stl_unsliced,
            arranged_stl,
            plain_input,
            unsliced_export,
        ),
        (&upward_report, sliced_plate, &completed),
    );
    pipe.finish_project();
    Ok(())
}
