use std::path::Path;

use ares_core::{ConfigOverrides, SliceError};

use crate::{
    CliFailure, SliceArgs,
    diagnostics::DiagnosticLog,
    failure::{StlExportFailure, is_preset_stage_error, preset_stage_failure},
    preset_sources::as_load_settings_files,
};

mod inputs;
mod output;
mod project;
mod routes;
mod saved;
mod validate;
pub(crate) use routes::requested;
pub(super) use routes::run_direct_with_report;
use routes::saved_project_bytes;
pub(crate) use validate::reject_unloadable_inputs;
use validate::{ExportRequest, load_presets, reject_unsupported, stl_failure};

pub(super) fn run(
    args: &SliceArgs,
    diagnostics: &mut DiagnosticLog,
    write_report: bool,
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    let outputdir = args.outputdir.as_deref().unwrap_or_else(|| Path::new("."));
    let clone_objects = args.clone_objects.clone();
    let load_filament_ids = args.load_filament_ids.clone();
    reject_unloadable_inputs(&args.inputs, outputdir)?;
    let unsupported = [
        (
            args.export_stl.is_none() && args.export_stls.is_none(),
            "--repair without an STL export action",
        ),
        (
            args.export_stl.is_some() && args.export_stls.is_some(),
            "--export-stl with --export-stls",
        ),
        (args.min_save.is_some(), "--min-save"),
        (args.plate.is_some(), "--plate"),
        (args.dump_moves.is_some(), "--dump-moves"),
        (args.overrides.is_some(), "--overrides"),
        (args.options.is_some(), "--options"),
        (args.output.is_some(), "-o"),
        (
            args.project_preset_catalog.is_some(),
            "--project-preset-catalog",
        ),
        (args.resources_dir.is_some(), "--resources-dir"),
        (args.progress, "--progress"),
    ];
    reject_unsupported(outputdir, &unsupported)?;
    export(
        ExportRequest {
            diagnostics,
            warnings,
            actions: &args.project_actions,
            inputs: &args.inputs,
            outputdir,
            selection: args.selection,
            export_stls: args.export_stls.as_deref(),
            datadir: args.datadir.as_deref(),
            convert_unit: args.convert_unit,
            orient: crate::orientation::diagnostic(args.orient == Some(1)),
            ensure_on_bed: false,
            arrange: match args.arrange {
                Some(0) => ares_core::CliArrangeMode::Disable,
                Some(1) => ares_core::CliArrangeMode::Force,
                _ => ares_core::CliArrangeMode::Auto,
            },
            arrange_options: (args.allow_rotations, args.align_to_y_axis),
            allow_multicolor_oneplate: args.allow_multicolor_oneplate,
            clone_objects,
            load_filament_ids,
            repetitions: 1,
            skip_objects: Vec::new(),
            allow_newer_file: args.allow_newer_file,
            enable_timelapse: false,
            skip_modified_gcodes: args.project_actions.skip_modified_gcodes,
            load_settings: args
                .load_settings
                .as_deref()
                .map(crate::split_native_list)
                .unwrap_or_default(),
            load_filaments: args
                .load_filaments
                .as_deref()
                .map(crate::split_native_list)
                .unwrap_or_default(),
            uptodate: args.uptodate,
            uptodate_settings: args.uptodate_settings.as_deref(),
            uptodate_filaments: args.uptodate_filaments.as_deref(),
            technology: Ok(()),
            overrides: ConfigOverrides::default(),
            adopt_stl: false,
            transforms: if args.repair == Some(true) {
                vec![ares_core::CliSavedProjectTransform::Repair]
            } else {
                Vec::new()
            },
            write_report,
            strict_mode: false,
        },
        admission,
    )
}

fn export(
    mut args: ExportRequest<'_>,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    let report_path = args.outputdir.join("result.stl");
    let failure = |kind, detail| stl_failure(&report_path, kind, detail);
    admission.record_warnings(&report_path, args.warnings);
    let inputs::ReadInputs { files, models } =
        inputs::take_inputs(args.inputs, &report_path, admission)?;
    std::mem::replace(&mut args.technology, Ok(()))?;
    let saved_any = files
        .iter()
        .any(|(bytes, filename)| ares_core::is_saved_project_input(bytes, filename));
    validate::reject_newer_project(
        admission.project(),
        &files,
        args.allow_newer_file,
        &report_path,
    )?;
    let all_stl_or_plain = files.iter().all(|(_, filename)| {
        crate::input_extension(Path::new(filename))
            .is_some_and(|ext| ["stl", "oltp", "3mf", "obj", "amf", "drc"].contains(&ext.as_str()))
    });
    let all_stl = files.iter().all(|(_, filename)| {
        crate::input_extension(Path::new(filename)).is_some_and(|ext| ext == "stl" || ext == "oltp")
    });
    let arranged = !args.arrange.disabled()
        && all_stl_or_plain
        && (!saved_any || files.len() > 1)
        && !files.is_empty();
    let saved_presets =
        saved_any && (!args.load_settings.is_empty() || !args.load_filaments.is_empty());
    let loaded = if arranged || saved_presets {
        Some(load_presets(
            args.datadir,
            (&args.load_settings, &args.load_filaments),
            (&mut args.overrides, args.adopt_stl),
            &report_path,
            (&mut *args.diagnostics, &mut *args.warnings),
        )?)
    } else {
        None
    };
    let raw_stl = loaded.is_none();
    let inputs = files
        .iter()
        .map(|(bytes, filename)| (bytes.as_slice(), *filename))
        .collect::<Vec<_>>();
    let source_paths = args
        .inputs
        .iter()
        .map(|path| {
            crate::positional_warnings::resolve_input(path)
                .display()
                .to_string()
        })
        .collect::<Vec<_>>();
    let inputs_paths = inputs
        .iter()
        .copied()
        .zip(&source_paths)
        .map(|((input, filename), path)| (input, filename, path.as_str()))
        .collect::<Vec<_>>();
    let saved_first = files
        .first()
        .is_some_and(|(bytes, filename)| ares_core::is_saved_project_input(bytes, filename));
    if !saved_first {
        let settings = loaded.as_ref().map_or_else(Vec::new, |presets| {
            as_load_settings_files(&presets.settings)
        });
        let filaments = loaded.as_ref().map_or_else(Vec::new, |presets| {
            as_load_settings_files(&presets.filaments)
        });
        let options = ares_core::CliInspectOptions {
            loaded_sources: loaded.as_ref().map(|presets| &presets.sources),
            arrange: Some(ares_core::CliArrangeMode::Disable),
            ..Default::default()
        };
        if let Ok(project) = ares_core::load_cli_inspect_project_with_options(
            &inputs,
            &settings,
            &filaments,
            &args.overrides,
            options,
        ) {
            let events = project
                .cli_palette_diagnostics(&args.overrides)
                .map_err(|error| {
                    preset_stage_failure(error, &mut *args.diagnostics, &report_path)
                })?;
            for event in events {
                args.diagnostics.saved_project_diagnostic(event);
            }
        }
    }
    let mut downward_machines = Vec::new();
    let mut saved_project_events = Vec::new();
    let artifacts = if saved_first {
        saved::export(
            (&mut args, loaded.as_ref()),
            &files,
            models,
            &source_paths[0],
            (
                admission,
                &report_path,
                &mut downward_machines,
                &mut saved_project_events,
            ),
        )?
    } else if args.ensure_on_bed {
        project::export_transformed_inputs(&inputs, &source_paths[0], loaded.as_ref(), &args)
    } else if let Some(loaded) = &loaded {
        let settings = as_load_settings_files(&loaded.settings);
        let filaments = as_load_settings_files(&loaded.filaments);
        let presets = loaded.request(&settings, &filaments, &args.overrides);
        if saved_presets && !arranged && args.transforms.is_empty() {
            ares_core::export_stls_with_presets(inputs.clone(), &presets, args.orient)
        } else if all_stl
            && models
                .iter()
                .all(|model| matches!(model, Some(ares_core::CliModel::Stl(_))))
        {
            let transforms = if args.transforms.is_empty() && args.convert_unit {
                vec![ares_core::CliSavedProjectTransform::ConvertUnit]
            } else {
                args.transforms.clone()
            };
            inputs::export_loaded_stls(
                (models, &files),
                &source_paths,
                presets,
                (args.arrange, args.orient, args.arrange_options),
                ((&args.clone_objects, &args.load_filament_ids), &transforms),
            )
        } else {
            let convert_only;
            let transforms = if args.transforms.is_empty() && args.convert_unit {
                convert_only = [ares_core::CliSavedProjectTransform::ConvertUnit];
                &convert_only[..]
            } else {
                &args.transforms[..]
            };
            ares_core::export_stls_arranged_cli_with_source_paths(
                inputs_paths.clone(),
                presets,
                ares_core::StlArrangeOptions {
                    orient: args.orient,
                    allow_rotations: args.arrange_options.0,
                    align_to_y_axis: args.arrange_options.1,
                },
                (args.arrange, &args.clone_objects, &args.load_filament_ids),
                transforms,
            )
        }
    } else if !args.transforms.is_empty() {
        routes::export_raw_transformed(inputs_paths.clone(), &args, &args.transforms)
    } else if args.convert_unit {
        let transforms = [ares_core::CliSavedProjectTransform::ConvertUnit];
        routes::export_raw_transformed(inputs_paths.clone(), &args, &transforms)
    } else {
        ares_core::export_stls_with_source_paths(inputs_paths.clone(), args.orient)
    }
    .map_err(|err| {
        if saved_any
            && matches!(
                &err,
                SliceError::InvalidInput(message)
                    if message == "The supplied file couldn't be read because it's empty."
            )
        {
            return CliFailure::empty_selected_import(&args.inputs[0], &report_path, err);
        }
        if is_preset_stage_error(&err) {
            return preset_stage_failure(err, &mut *args.diagnostics, &report_path);
        }
        match &err {
            SliceError::InvalidInput(_)
                if let Some(input) = crate::project_checks::unreadable_stl(args.inputs) =>
            {
                CliFailure::invalid_model_input(
                    input,
                    #[cfg(target_os = "linux")]
                    &report_path,
                )
            }
            SliceError::ModelRead(_)
                if args.inputs.len() == 1
                    && args.inputs[0]
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("drc")) =>
            {
                CliFailure::invalid_model_input(
                    &args.inputs[0],
                    #[cfg(target_os = "linux")]
                    &report_path,
                )
            }
            SliceError::UnsupportedProjectFeature(reason) => failure(
                StlExportFailure::Unsupported,
                format!("unsupported {reason}"),
            ),
            SliceError::ModelRead(_) if args.inputs.len() == 1 => CliFailure::invalid_model_input(
                &args.inputs[0],
                #[cfg(target_os = "linux")]
                &report_path,
            ),
            SliceError::InvalidInput(detail)
                if args.inputs.len() == 1
                    && matches!(
                        crate::input_extension(&args.inputs[0]).as_deref(),
                        Some("stl" | "3mf")
                    )
                    && detail.starts_with("invalid project model XML:") =>
            {
                CliFailure::invalid_model_input(
                    &args.inputs[0],
                    #[cfg(target_os = "linux")]
                    &report_path,
                )
            }
            SliceError::EmptySelectedPlate => {
                CliFailure::empty_selected_import(&args.inputs[0], &report_path, err)
            }
            SliceError::AssemblyArrangeFailed
            | SliceError::InvalidPlateSelection { .. }
            | SliceError::MissingProjectPlate(_)
            | SliceError::NoSuitableObjects(_)
            | SliceError::NoPrintableObjectsAfterSkip { .. }
            | SliceError::EmptyVolumeBeforeApply
            | SliceError::PartlyOutside(_)
            | SliceError::EmptyVolumeAfterUnrotatedArrange { .. }
            | SliceError::PostProcessNotSupported
            | SliceError::InvalidValuesInProject(_) => crate::failure::slice_error_to_failure(
                err.clone(),
                &report_path,
                #[cfg(target_os = "linux")]
                0,
            ),
            SliceError::StlRepairOrderDependentHole => {
                failure(StlExportFailure::Unsupported, err.to_string())
            }
            SliceError::GroundFacePointMiss => {
                let upward = if saved_any && let Some(loaded) = &loaded {
                    let input = saved_project_bytes(&files);
                    loaded
                        .saved_diagnostics(input, files.len() > 1, &mut *args.diagnostics)
                        .ok()
                } else {
                    None
                };
                let failure = crate::direct_stl::ground::point_miss_failure(
                    &report_path,
                    Some(&mut *args.diagnostics),
                );
                match upward {
                    Some(upward) => failure.with_upward_report(upward),
                    None => failure,
                }
            }
            _ => failure(StlExportFailure::Input, err.to_string()),
        }
    })?;
    let presets = match loaded {
        Some(presets) => presets,
        None => load_presets(
            args.datadir,
            (&args.load_settings, &args.load_filaments),
            (&mut args.overrides, args.adopt_stl),
            &report_path,
            (&mut *args.diagnostics, &mut *args.warnings),
        )?,
    };
    if raw_stl && all_stl && (!args.load_settings.is_empty() || !args.load_filaments.is_empty()) {
        validate::validate_raw_stages(
            &inputs,
            &presets,
            &args.overrides,
            &report_path,
            &mut *args.diagnostics,
        )?;
    }
    let upward_machines = match files.as_slice() {
        [(input, _), rest @ ..] if saved_first => {
            let upward = presets.saved_diagnostics(input, !rest.is_empty(), args.diagnostics)?;
            for event in std::mem::take(&mut saved_project_events) {
                args.diagnostics.saved_project_diagnostic(event);
            }
            upward
        }
        _ => Vec::new(),
    };
    #[cfg(not(target_os = "linux"))]
    let _ = upward_machines;
    let dir = args
        .export_stls
        .filter(|path| !path.as_os_str().is_empty())
        .map_or_else(|| args.outputdir.join("stl"), Path::to_path_buf);
    output::write_artifacts(&dir, artifacts, &report_path, &mut *args.diagnostics)?;
    validate::write_report(
        &report_path,
        (&upward_machines, &downward_machines),
        (args.write_report, args.strict_mode),
        args.warnings,
    );
    Ok(())
}
