use std::{fs, path::Path};

use ares_core::LoadSettingsRequest;

use crate::{
    CliFailure,
    args::DirectSliceArgs,
    preset_sources::{as_load_settings_files, read_preset_files, take_cli_config_overrides},
};

mod plain;
mod saved;
mod stl;

fn destination(output: &Path, outputdir: Option<&Path>) -> std::path::PathBuf {
    outputdir.map_or_else(
        || output.to_owned(),
        |dir| {
            // Native concatenates the string rather than treating an absolute
            // export filename as overriding --outputdir.
            let mut path = dir.as_os_str().to_owned();
            path.push("/");
            path.push(output);
            path.into()
        },
    )
}

pub(super) async fn run_direct(
    args: &mut DirectSliceArgs,
    output: &Path,
    warnings: &mut crate::PositionalWarnings,
) -> Result<(), CliFailure> {
    let basename = output.file_name() == Some(output.as_os_str());
    let output = destination(output, args.outputdir.as_deref());
    let stl = args.inputs.iter().all(|path| {
        path.extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("stl"))
    });
    let sliced = args.selection.is_some();
    let publish_stl_gcode = stl
        && args.inputs.len() == 1
        && args.selection == Some(0)
        && args.load_settings.is_some()
        && args.load_filaments.is_some();
    let plain_input = plain::candidate(args, basename);
    let supports_min_save =
        sliced && (!stl || (publish_stl_gcode && args.outputdir.is_some() && basename));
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
    let orient_stl = args.orient == Some(1) && stl && !sliced && !refresh_default_filament;
    let orient_saved = args.orient == Some(1) && !stl && !sliced && args.inputs.len() == 1;
    let arrange_saved = args.arrange.forced() && !stl && !sliced && args.inputs.len() == 1;
    let arranged_stl =
        stl && args.inputs.len() > 1 && args.selection == Some(0) && args.arrange.forced();
    args.diagnostics.startup_version();
    let unsupported = [
        (
            args.selection.is_some_and(|plate| {
                if stl {
                    plate != 0 && plate != 1
                } else {
                    plate < 0
                        || (plate != 1
                            && (args.min_save || args.load_settings.is_some())
                            && !plain_input)
                }
            }),
            "--slice",
        ),
        (
            sliced
                && args.outputdir.is_some()
                && !publish_stl_gcode
                && !plain_input
                && !saved::can_publish(args, basename),
            "--outputdir",
        ),
        (
            sliced && !stl && args.load_filaments.is_some() && !plain_input,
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
    reject_unsupported(&output, &unsupported)?;
    let failed = |detail| CliFailure::project_export(&output, false, detail);
    if args.inputs.len() != 1 && !arranged_stl {
        return Err(failed(
            "3MF export requires exactly one input model".to_owned(),
        ));
    }
    let overrides = if sliced && stl {
        Default::default()
    } else {
        take_cli_config_overrides(args)?
    };
    let models = args
        .inputs
        .iter()
        .map(|path| read_model(path, &output))
        .collect::<Result<Vec<_>, _>>()?;
    let version_report = args
        .outputdir
        .as_deref()
        .unwrap_or_else(|| Path::new("."))
        .join("result.json");
    if let [(input, filename)] = models.as_slice()
        && !sliced
        && Path::new(filename)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
    {
        crate::check_positional_project_version(input, args.allow_newer_file, &version_report)?;
    }
    let mut upward_report = Vec::new();
    let unsliced_project = if !stl && !sliced {
        let (input, filename) = &models[0];
        let project = ares_core::CliUnsliced3mf::admit(input, filename)
            .map_err(|error| failed(error.to_string()))?;
        warnings.record(&args.inputs[0], &version_report, project.substitutions());
        if let Some(source) = project
            .upward_source()
            .map_err(|error| failed(error.to_string()))?
        {
            let resources = crate::installed_resources::resolve(None)?;
            let machine = crate::compatible_machine::read_machine_full(Some(source), &resources)?;
            upward_report = source
                .select(ares_core::UpwardMachineInput::FetchOriginal(
                    machine.as_deref(),
                ))
                .map_err(|error| failed(error.to_string()))?;
        }
        Some(project.with_volume_repair(args.repair == Some(true)))
    } else {
        None
    };
    let settings_files = read_preset_files(args.load_settings.as_deref().unwrap_or_default())?;
    let filament_files = read_preset_files(args.load_filaments.as_deref().unwrap_or_default())?;
    let settings = as_load_settings_files(&settings_files);
    let filaments = as_load_settings_files(&filament_files);
    let presets = LoadSettingsRequest {
        loaded_sources: None,
        settings: &settings,
        filaments: &filaments,
    };
    let mut sliced_plate = ares_core::SlicedPlate::default();
    let mut completed = Vec::new();
    let archive = if plain_input {
        plain::export(
            args,
            (&models[0].0, models[0].1),
            presets,
            (&overrides, &mut sliced_plate),
            &output,
        )?
    } else if stl {
        let catalog = if sliced {
            let resources = crate::installed_resources::resolve(None)?;
            crate::project_presets::sliced_export_catalog(&resources, None)?
        } else {
            None
        };
        let loose_gcode = args
            .outputdir
            .as_deref()
            .filter(|_| publish_stl_gcode)
            .map(|dir| dir.join("plate_1.gcode"));
        let ground =
            if !sliced && (placement == ares_core::Placement::None || args.arrange.forced()) {
                args.ground.selection(&version_report)?
            } else {
                None
            };
        let filename = models[0].1;
        let metadata = args.model_metadata();
        match stl::import_models(models, args.convert_unit, args.saved_transform.ordered()) {
            Ok(mut imported) => {
                if let Some(face) = ground {
                    let outcome = imported[0].apply_ground_face(face);
                    crate::direct_stl::ground::admit_outcome(
                        outcome == ares_core::GroundFaceOutcome::PointMiss,
                        outcome == ares_core::GroundFaceOutcome::Laid,
                        &version_report,
                        Some(&mut args.diagnostics),
                    )?;
                }
                stl::export_stl(
                    (filename, imported),
                    (presets, &overrides),
                    (
                        args.selection,
                        placement,
                        orient_stl,
                        &args.arrange,
                        args.uptodate,
                    ),
                    (&mut sliced_plate, loose_gcode.as_deref()),
                    (args.min_save, catalog.as_ref(), &metadata),
                )
                .await
            }
            Err(error) => Err(error),
        }
    } else if let Some(project) = unsliced_project {
        let (refresh, catalog) = crate::native_refresh::load_for_saved_export(
            args,
            &project,
            &presets,
            #[cfg(target_os = "linux")]
            &version_report,
        )?;
        args.diagnostics.project_vendors(
            project.upward_source().ok().flatten(),
            (presets.settings, presets.filaments),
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
            (&mut upward_report, &mut completed, &overrides),
        )?
    }
    .map_err(|err| {
        use ares_core::SliceError;
        let slice_failure = |error| {
            crate::failure::slice_error_to_failure(
                error,
                &output,
                #[cfg(target_os = "linux")]
                0,
            )
        };
        match err {
            SliceError::StlModelRead(_) if stl && args.inputs.len() == 1 => {
                CliFailure::invalid_stl_input(
                    &args.inputs[0],
                    #[cfg(target_os = "linux")]
                    &version_report,
                )
            }
            SliceError::InvalidValuesInProject(_) if !sliced => slice_failure(err),
            SliceError::InvalidValuesInProject(_) if sliced && !stl => {
                slice_failure(err).with_upward_report(std::mem::take(&mut upward_report))
            }
            SliceError::ProcessNotCompatible => slice_failure(err),
            SliceError::FileVersionNotSupported => crate::failure::slice_error_to_failure(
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
            other => failed(other.to_string()),
        }
    })?;
    fs::write(&output, archive).map_err(|err| failed(err.to_string()))?;
    #[cfg(target_os = "linux")]
    if stl || plain_input {
        if let Some(selection) = args.selection {
            crate::result_json::Success {
                strict_mode: args.strict,
                output: &version_report,
                plate: 1,
                plate_index: selection as u32,
                sliced_plate,
                upward_machines: &upward_report,
                downward_machines: &[],
            }
            .write(warnings.take());
        } else {
            crate::result_json::write_action_result(
                &version_report,
                (0, "Success."),
                (0, args.strict),
                &upward_report,
                &warnings.take(),
            );
        }
    } else if let Some(selection) = args.selection {
        crate::result_json::write_plate_batch(
            &version_report,
            (selection as u32, args.strict),
            warnings.take(),
            (&upward_report, &[]),
            &completed,
        );
    } else {
        crate::result_json::write_action_result(
            &version_report,
            (0, "Success."),
            (0, args.strict),
            &upward_report,
            &warnings.take(),
        );
    }
    Ok(())
}

fn reject_unsupported(output: &Path, unsupported: &[(bool, &str)]) -> Result<(), CliFailure> {
    if let Some((_, option)) = unsupported.iter().find(|(present, _)| *present) {
        return Err(unsupported_option(output, option));
    }
    Ok(())
}

fn unsupported_option(output: &Path, option: &str) -> CliFailure {
    CliFailure::project_export(
        output,
        true,
        format!("unsupported 3MF export option {option}"),
    )
}

fn write_loose_gcode(
    path: &Path,
    bytes: &[u8],
    plate: &ares_core::SlicedPlate,
) -> Result<(), ares_core::SliceError> {
    fs::write(path, bytes).map_err(|error| ares_core::SliceError::Slicing {
        message: format!("{}: {error}", path.display()),
        plate_index: 1,
        layer_height: plate.layer_height,
        wall_loops: plate.wall_loops,
        sparse_infill_density: plate.sparse_infill_density,
    })
}

fn read_model<'a>(path: &'a Path, output: &Path) -> Result<(Vec<u8>, &'a str), CliFailure> {
    let failed = |detail| CliFailure::project_export(output, false, detail);
    let input = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            return Err(CliFailure::missing_input(
                path,
                #[cfg(target_os = "linux")]
                output,
            ));
        }
        Err(err) => return Err(failed(err.to_string())),
    };
    let filename = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| failed("invalid source filename".to_owned()))?;
    Ok((input, filename))
}
