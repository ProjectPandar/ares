use std::{fs, path::Path};

use ares_core::{LoadSettingsRequest, SlicerContext};

use crate::{
    CliFailure,
    args::DirectSliceArgs,
    preset_sources::{as_load_settings_files, read_preset_files},
};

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
    let supports_min_save =
        sliced && (!stl || (publish_stl_gcode && args.outputdir.is_some() && basename));
    let placement = if args.arrange.disabled() {
        ares_core::Placement::None
    } else {
        ares_core::Placement::Arrange
    };
    let arranged_stl =
        stl && args.inputs.len() > 1 && args.selection == Some(0) && args.arrange.forced();
    if stl {
        args.diagnostics.startup_version();
    }
    let unsupported = [
        (
            args.selection
                .is_some_and(|plate| plate != 1 && !(stl && plate == 0)),
            "--slice",
        ),
        (
            sliced && args.outputdir.is_some() && !publish_stl_gcode,
            "--outputdir",
        ),
        (
            sliced && !stl && args.load_settings.is_some(),
            "--load-settings",
        ),
        (
            sliced && !stl && args.load_filaments.is_some(),
            "--load-filaments",
        ),
        (!stl && args.arrange.forced(), "--arrange"),
        (!stl && args.convert_unit, "--convert-unit"),
        (args.orient.is_some_and(|value| value != 0), "--orient"),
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
    let unsliced_project = if !stl && !sliced {
        let (input, filename) = &models[0];
        let project = ares_core::CliUnsliced3mf::admit(input, filename)
            .map_err(|error| failed(error.to_string()))?;
        warnings.record(&args.inputs[0], &version_report, project.substitutions());
        Some(project)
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
    let mut upward_report = Vec::new();
    let mut sliced_plate = ares_core::SlicedPlate::default();
    let archive = if stl {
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
        stl::export_stl(
            models,
            presets,
            (args.selection, placement, args.convert_unit),
            (&mut sliced_plate, loose_gcode.as_deref()),
            (args.min_save, catalog.as_ref()),
        )
        .await
    } else if let Some(project) = unsliced_project {
        let (refresh, catalog) = crate::native_refresh::load_for_saved_export(
            args,
            &project,
            &presets,
            #[cfg(target_os = "linux")]
            &version_report,
        )?;
        project.export_with_refresh(
            presets,
            refresh.as_ref(),
            catalog.as_ref(),
            (args.uptodate, args.project_actions.skip_modified_gcodes),
        )
    } else {
        let (input, filename) = &models[0];
        let admitted = ares_core::CliSavedSlicedProject::admit(input, args.allow_newer_file)
            .and_then(|mut project| {
                project.check_post_process()?;
                warnings.record(&args.inputs[0], &version_report, project.substitutions());
                Ok((project.take_upward_source()?, project))
            });
        match admitted {
            Ok((source, project)) => {
                let resources = crate::installed_resources::resolve(None)?;
                let refresh = source
                    .as_ref()
                    .filter(|_| args.uptodate)
                    .map(|source| {
                        crate::native_refresh::load_for_project(
                            Some(&resources),
                            args.uptodate_settings.as_deref(),
                            args.uptodate_filaments.as_deref(),
                            source,
                            #[cfg(target_os = "linux")]
                            &version_report,
                        )
                    })
                    .transpose()?;
                let catalog_source = source.as_ref().filter(|_| refresh.is_none());
                let original =
                    crate::compatible_machine::read_machine_full(catalog_source, &resources)?;
                let catalog =
                    crate::project_presets::sliced_export_catalog(&resources, catalog_source)?;
                project.export_with_report(
                    filename,
                    args.min_save,
                    (
                        catalog.as_ref(),
                        refresh.as_ref(),
                        ares_core::CliUpwardMachine {
                            source,
                            input: refresh.as_ref().map_or(
                                ares_core::UpwardMachineInput::FetchOriginal(original.as_deref()),
                                ares_core::UpwardMachineInput::RetainedRefresh,
                            ),
                            report: &mut upward_report,
                        },
                    ),
                    (SlicerContext::new(0), &mut sliced_plate),
                )
            }
            Err(error) => Err(error),
        }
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
            other => failed(other.to_string()),
        }
    })?;
    fs::write(&output, archive).map_err(|err| failed(err.to_string()))?;
    #[cfg(target_os = "linux")]
    if stl {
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
    } else {
        if sliced {
            crate::result_json::Success {
                strict_mode: args.strict,
                output: &version_report,
                plate: 1,
                plate_index: 1,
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
                &[],
                &warnings.take(),
            );
        }
    }
    Ok(())
}

fn reject_unsupported(output: &Path, unsupported: &[(bool, &str)]) -> Result<(), CliFailure> {
    if let Some((_, option)) = unsupported.iter().find(|(present, _)| *present) {
        return Err(CliFailure::project_export(
            output,
            true,
            format!("unsupported 3MF export option {option}"),
        ));
    }
    Ok(())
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
