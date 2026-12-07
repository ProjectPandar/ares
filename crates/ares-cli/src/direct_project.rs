use std::{cell::RefCell, fs, io, path::Path};

use ares_core::{
    CliFilamentMaps, CliPresetProject, CliProjectSliceRequest, CliUpwardMachine, ConfigOverrides,
    GenerationMetadata, LoadSettingsSliceRequest, Placement, ProcessedGCode, SliceError,
    SlicedPlate, SlicerContext, UpwardMachineInput, UpwardMachineSource,
};

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slice_error_to_failure},
    gcode_file_sink::{AtomicFileSink, PlateSink},
    native_refresh,
    preset_sources::{apply_default_filament, as_load_settings_files, read_preset_files},
    slice_plates::{self, PlateOptions},
};

mod data_dir;
mod time_limit;

pub(super) async fn run(
    mut args: DirectSliceArgs,
    warnings: &mut crate::PositionalWarnings,
) -> Result<(), CliFailure> {
    let datadir = args
        .datadir
        .as_deref()
        .filter(|path| !path.as_os_str().is_empty());
    data_dir::ensure(datadir);
    let selection = args
        .selection
        .expect("--slice is required without a subcommand");
    let plate = u32::try_from(selection).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "select a project plate with --slice <n>",
        )
    })?;
    let mut overrides = ConfigOverrides::for_cli_filament_maps(
        plate != 0,
        CliFilamentMaps {
            extruders: args.filament_map.take(),
            nozzles: args.filament_nozzle_map.take(),
            volumes: args.filament_volume_map.take(),
        },
    );
    if let Some(types) = args.nozzle_volume_type.take() {
        overrides = overrides
            .with_cli_nozzle_volume_type(types)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    }
    if plate == 0
        && let Some((_, flag)) = [
            (args.strict, "--strict"),
            (args.export_statistics, "--export-statistics"),
        ]
        .into_iter()
        .find(|(present, _)| *present)
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{flag} is not supported with --slice 0 for a saved project"),
        )
        .into());
    }
    let input = &args.inputs[0];
    let directory = args.outputdir.as_deref();
    let output = directory
        .unwrap_or_else(|| Path::new(""))
        .join(format!("plate_{}.gcode", plate.max(1)));
    apply_default_filament(&mut args.load_filaments, args.load_defaultfila, &output)?;
    let files = (
        args.load_settings.as_deref(),
        args.load_filaments.as_deref(),
    );
    let bytes = match fs::read(input) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(CliFailure::missing_input(
                input,
                #[cfg(target_os = "linux")]
                &output,
            ));
        }
        Err(error) => return Err(error.into()),
    };
    let context = args.project_actions.context(SlicerContext::new(0));
    if plate == 0 {
        return slice_plates::run(
            PlateOptions {
                input,
                directory,
                actions: &args.project_actions,
                datadir,
                time_limit: args.mstpp.last().copied().unwrap_or_default(),
                load_settings: files.0.map(crate::preset_sources::borrow_preset_labels),
                load_filaments: files.1.map(crate::preset_sources::borrow_preset_labels),
                project_preset_catalog: None,
                resources_dir: None,
                uptodate: args.uptodate && files.0.is_none() && files.1.is_none(),
                uptodate_settings: args.uptodate_settings.as_deref(),
                uptodate_filaments: args.uptodate_filaments.as_deref(),
                orient: args.orient == Some(1),
                allow_newer_file: args.allow_newer_file,
                no_check: args.no_check,
                strict: args.strict,
                diagnostics: Some(&mut args.diagnostics),
                #[cfg(target_os = "linux")]
                report_plate: 1,
            },
            selection,
            &bytes,
            &overrides,
            (
                context
                    .with_max_triangle_count(args.mtcpp.unwrap_or_default())
                    .with_cli_saved_transforms(args.saved_transform.ordered())
                    .with_cli_force_arrange(args.arrange.forced())
                    .with_no_check(args.no_check)
                    .with_cli_path_conflict_check()
                    .with_enable_timelapse(args.enable_timelapse),
                warnings,
            ),
        );
    }
    let map_err = |error| {
        slice_error_to_failure(
            error,
            &output,
            #[cfg(target_os = "linux")]
            plate,
        )
    };
    let mut project = CliPresetProject::open(&bytes, args.allow_newer_file).map_err(map_err)?;
    let orient = args.saved_orientation(&project).map_err(map_err)?;
    project.check_post_process(&context).map_err(map_err)?;
    warnings.record(input, &output, project.substitutions());
    enum ProjectPresets<'a> {
        Replace(&'a [String], Option<&'a [String]>),
        Saved {
            source: Option<UpwardMachineSource>,
            machine: Option<Vec<u8>>,
            catalog: Option<Box<ares_core::PresetCatalogHandle>>,
            refresh: Option<Box<ares_core::NativeRefreshPresets>>,
        },
    }
    let presets = match files {
        (None, None) => {
            let source = project
                .take_upward_source()
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
            let refresh = if args.uptodate {
                source
                    .as_ref()
                    .map(|source| {
                        native_refresh::load_for_project(
                            None,
                            args.uptodate_settings.as_deref(),
                            args.uptodate_filaments.as_deref(),
                            source,
                            #[cfg(target_os = "linux")]
                            &output,
                        )
                    })
                    .transpose()?
            } else {
                None
            };
            if let Some(refresh) = refresh {
                ProjectPresets::Saved {
                    source,
                    machine: None,
                    catalog: None,
                    refresh: Some(Box::new(refresh)),
                }
            } else {
                let resources = crate::installed_resources::resolve(None)?;
                let machine =
                    crate::compatible_machine::read_machine_full(source.as_ref(), &resources)?;
                let catalog = crate::project_presets::retained_printer_catalog(
                    &resources,
                    source.as_ref(),
                    false,
                )?;
                ProjectPresets::Saved {
                    source,
                    machine,
                    catalog: catalog.map(Box::new),
                    refresh: None,
                }
            }
        }
        (settings, filaments) => ProjectPresets::Replace(settings.unwrap_or_default(), filaments),
    };
    let mut downward_machines = Vec::new();
    let targets = crate::downward::load(&args.project_actions, &output)?;
    let context = crate::custom_gcodes::load(
        context
            .with_cli_manual_filament_check()
            .with_cli_saved_transforms(args.saved_transform.ordered())
            .with_no_check(args.no_check)
            .with_cli_path_conflict_check()
            .with_enable_timelapse(args.enable_timelapse)
            .with_downward_check(&targets, &mut downward_machines),
        args.project_actions.load_custom_gcodes.as_deref(),
        &output,
        plate as i32 - 1,
    )?;
    let diagnostics = RefCell::new(args.diagnostics);
    let mut log_validation_warning = |warning: &str| {
        diagnostics
            .borrow_mut()
            .warning(format_args!("got warnings: {warning}"));
    };
    let context = context.with_validation_warning(&mut log_validation_warning);
    enum DirectOutcome {
        Buffered(ProcessedGCode),
        Streamed(ares_core::StreamedGCode, PlateSink),
    }
    let mut sliced_plate = SlicedPlate::default();
    let mut upward_machines = Vec::new();
    let timer = time_limit::start(args.mstpp.last().copied().unwrap_or_default());
    let outcome = match presets {
        ProjectPresets::Replace(settings, filaments) => {
            let processed = slice_with_replacement(
                (input, project, plate, &output),
                (settings, filaments, datadir, &overrides),
                context.with_cli_force_arrange(args.arrange.forced()),
                &mut sliced_plate,
                args.export_statistics,
            )?;
            upward_machines = std::mem::take(&mut sliced_plate.upward_machines);
            processed.map(DirectOutcome::Buffered)
        }
        ProjectPresets::Saved {
            source,
            machine,
            catalog,
            refresh,
        } => {
            let mut sink = directory.map_or(PlateSink::Discard, |_| {
                PlateSink::File(AtomicFileSink::new_with_parent(output.clone(), None))
            });
            let streamed = project.slice_project_to_sink(
                CliProjectSliceRequest {
                    plate: Some(plate),
                    overrides: &overrides,
                    record_moves: args.export_statistics,
                    orient,
                    upward: CliUpwardMachine {
                        source,
                        input: match refresh.as_deref() {
                            Some(refresh) => UpwardMachineInput::RetainedRefresh(refresh),
                            None => UpwardMachineInput::FetchOriginal(machine.as_deref()),
                        },
                        report: &mut upward_machines,
                    },
                    sliced_plate: &mut sliced_plate,
                },
                (
                    GenerationMetadata::default(),
                    (catalog.as_deref(), refresh.as_deref()),
                ),
                context.with_cli_force_arrange(args.arrange.forced()),
                &mut sink,
            );
            if streamed.is_err()
                && let Some(io_error) = sink.take_error()
            {
                return Err(io_error.into());
            }
            streamed.map(|streamed| DirectOutcome::Streamed(streamed, sink))
        }
    };
    let mut diagnostics = diagnostics.into_inner();
    let outcome = outcome.map_err(|error| {
        if matches!(&error, SliceError::CustomGCode { .. }) {
            diagnostics.error(format_args!(
                "found slicing or export error for partplate {plate}"
            ));
        }
        if let Some(failure) = crate::failure::slicing::path_conflict(
            &error,
            &mut diagnostics,
            #[cfg(target_os = "linux")]
            &output,
            plate,
            #[cfg(target_os = "linux")]
            &sliced_plate,
        ) {
            return failure
                .with_upward_report(upward_machines.clone())
                .with_downward_report(downward_machines.clone());
        }
        #[cfg(target_os = "linux")]
        let detail = match &error {
            ares_core::SliceError::Validate { message, .. } if args.no_check => {
                Some(message.clone())
            }
            _ => None,
        };
        let failure =
            CliFailure::selected_project_error(error, &output, (plate, files == (None, None)))
                .with_upward_report(upward_machines.clone())
                .with_downward_report(downward_machines.clone());
        #[cfg(target_os = "linux")]
        let failure = failure.with_validation_detail(detail);
        failure
    })?;
    crate::failure::slicing::check_direct(
        (&mut diagnostics, args.no_check, args.strict),
        #[cfg(target_os = "linux")]
        &output,
        (plate, &sliced_plate),
        &upward_machines,
    )
    .map_err(|failure| failure.with_downward_report(downward_machines.clone()))?;
    match outcome {
        DirectOutcome::Buffered(processed) => {
            if let Some(directory) = directory {
                if !directory.exists() {
                    fs::create_dir(directory)?;
                }
                crate::statistics::write(&output, processed, args.export_statistics, plate)?;
            }
        }
        DirectOutcome::Streamed(streamed, sink) => {
            sink.commit()?;
            if directory.is_some() && args.export_statistics {
                crate::statistics::write_sidecar(&output, &streamed.result, plate)?;
            }
        }
    }
    time_limit::check(timer, &output, &mut diagnostics, plate, &sliced_plate)?;
    #[cfg(target_os = "linux")]
    crate::result_json::Success {
        strict_mode: args.strict,
        output: &output,
        plate,
        plate_index: plate,
        sliced_plate,
        upward_machines: &upward_machines,
        downward_machines: &downward_machines,
    }
    .write(warnings.take());
    Ok(())
}

fn slice_with_replacement(
    (input, admitted, plate, output): (&Path, CliPresetProject<'_>, u32, &Path),
    (settings, filaments, datadir, overrides): (
        &[String],
        Option<&[String]>,
        Option<&Path>,
        &ConfigOverrides,
    ),
    context: SlicerContext<'_>,
    sliced_plate: &mut SlicedPlate,
    record_moves: bool,
) -> Result<Result<ProcessedGCode, SliceError>, CliFailure> {
    let settings_files = read_preset_files(settings)?;
    let filament_files = read_preset_files(filaments.unwrap_or_default())?;
    let settings = as_load_settings_files(&settings_files);
    let filaments = as_load_settings_files(&filament_files);
    let loaded_sources = datadir
        .map(|datadir| {
            slice_plates::sources_for_slice(
                Some(datadir),
                settings.iter().chain(&filaments).copied(),
                output,
                #[cfg(target_os = "linux")]
                plate,
            )
        })
        .transpose()?;
    let filename = input
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid model filename"))?
        .to_string_lossy();
    Ok(admitted.slice_with_load_settings_processed(
        LoadSettingsSliceRequest {
            filename: &filename,
            catalog_json: None,
            loaded_sources: loaded_sources.as_ref(),
            uptodate: false,
            settings: &settings,
            filaments: &filaments,
            plate: Some(plate),
            overrides,
            placement: Placement::None,
            orient: false,
            sliced_plate,
        },
        GenerationMetadata::default(),
        context,
        record_moves,
    ))
}
