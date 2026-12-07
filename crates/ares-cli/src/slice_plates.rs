use std::{cell::RefCell, fs, io, path::Path, rc::Rc};

use ares_core::{
    CliPlateFailureKind, CliPlatesRequest, CliPlatesSettings, CliUpwardMachine, ConfigOverrides,
    GenerationMetadata, LoadSettingsFile, SliceError, SlicerContext, UpwardMachineInput,
};

mod time_limit;

use crate::{
    SliceArgs,
    args::ProjectActionArgs,
    diagnostics::DiagnosticLog,
    failure::{CliFailure, slice_error_to_failure},
    native_refresh,
    preset_sources::{as_load_settings_files, read_preset_files},
};

pub(super) struct PlateOptions<'a> {
    pub input: &'a Path,
    pub directory: Option<&'a Path>,
    pub actions: &'a ProjectActionArgs,
    pub datadir: Option<&'a Path>,
    pub load_settings: Option<Vec<&'a str>>,
    pub load_filaments: Option<Vec<&'a str>>,
    pub project_preset_catalog: Option<&'a Path>,
    pub resources_dir: Option<&'a Path>,
    pub uptodate: bool,
    pub uptodate_settings: Option<&'a str>,
    pub uptodate_filaments: Option<&'a str>,
    pub orient: bool,
    pub allow_newer_file: bool,
    pub no_check: bool,
    pub strict: bool,
    pub time_limit: i32,
    pub diagnostics: Option<&'a mut DiagnosticLog>,
    #[cfg(target_os = "linux")]
    pub report_plate: u32,
}

impl<'a> From<&'a SliceArgs> for PlateOptions<'a> {
    fn from(args: &'a SliceArgs) -> Self {
        Self {
            input: args.input(),
            directory: output_directory(args),
            actions: &args.project_actions,
            datadir: args.datadir.as_deref(),
            load_settings: args.load_settings.as_deref().map(crate::split_native_list),
            load_filaments: args.load_filaments.as_deref().map(crate::split_native_list),
            project_preset_catalog: args.project_preset_catalog.as_deref(),
            resources_dir: args.resources_dir.as_deref(),
            uptodate: args.uptodate,
            uptodate_settings: args.uptodate_settings.as_deref(),
            uptodate_filaments: args.uptodate_filaments.as_deref(),
            orient: args.orient == Some(1),
            allow_newer_file: args.allow_newer_file,
            no_check: false,
            strict: false,
            time_limit: 0,
            diagnostics: None,
            #[cfg(target_os = "linux")]
            report_plate: args.plate.unwrap_or(1),
        }
    }
}

pub(super) fn run(
    args: PlateOptions<'_>,
    selection: i32,
    input: &[u8],
    overrides: &ConfigOverrides,
    (context, warnings): (SlicerContext<'_>, &mut crate::PositionalWarnings),
) -> Result<(), CliFailure> {
    let directory = args.directory;
    let result_path = directory
        .unwrap_or_else(|| Path::new("."))
        .join("plate_1.gcode");
    let filename = args
        .input
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid model filename"))?;
    let loaded_files = args.load_settings.is_some() || args.load_filaments.is_some();
    let map_err = |error| {
        slice_error_to_failure(
            error,
            &result_path,
            #[cfg(target_os = "linux")]
            args.report_plate,
        )
    };
    let mut admitted =
        ares_core::CliPresetProject::open(input, args.allow_newer_file).map_err(map_err)?;
    if args.orient && !admitted.is_bbl_family_3mf() {
        return Err(map_err(SliceError::InvalidInput(
            "--orient requires a saved Orca/BBL 3MF".into(),
        )));
    }
    admitted.check_post_process(&context).map_err(map_err)?;
    let context = context.with_cli_manual_filament_check();
    warnings.record(args.input, &result_path, admitted.substitutions());
    let catalog = args
        .project_preset_catalog
        .map(fs::read_to_string)
        .transpose()?;
    let settings_files = read_preset_files(args.load_settings.as_deref().unwrap_or_default())?;
    let filament_files = read_preset_files(args.load_filaments.as_deref().unwrap_or_default())?;
    let settings = as_load_settings_files(&settings_files);
    let filaments = as_load_settings_files(&filament_files);
    let loaded_sources;
    let system_catalog;
    let refresh;
    let (settings, source, machine_full) = if loaded_files {
        loaded_sources = sources_for_slice(
            args.datadir,
            settings.iter().chain(&filaments).copied(),
            &result_path,
            #[cfg(target_os = "linux")]
            args.report_plate,
        )?;
        (
            CliPlatesSettings::Files {
                settings: &settings,
                filaments: &filaments,
                catalog_json: catalog.as_deref(),
                loaded_sources: Some(&loaded_sources),
                uptodate: args.uptodate,
            },
            None,
            None,
        )
    } else if let Some(json) = catalog.as_deref() {
        let source = admitted
            .take_upward_source()
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
        (
            CliPlatesSettings::Catalog {
                json,
                uptodate: args.uptodate,
            },
            source,
            None,
        )
    } else {
        let source = admitted
            .take_upward_source()
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
        if args.uptodate
            && let Some(source) = source
        {
            refresh = native_refresh::load_for_project(
                args.resources_dir,
                args.uptodate_settings,
                args.uptodate_filaments,
                &source,
                #[cfg(target_os = "linux")]
                &result_path,
            )?;
            (
                CliPlatesSettings::RetainedRefresh(&refresh),
                Some(source),
                None,
            )
        } else {
            let resources = crate::installed_resources::resolve(args.resources_dir)?;
            let machine =
                crate::compatible_machine::read_machine_full(source.as_ref(), &resources)?;
            system_catalog = crate::project_presets::retained_printer_catalog(
                &resources,
                source.as_ref(),
                args.resources_dir.is_some(),
            )?;
            (
                CliPlatesSettings::Embedded {
                    system_catalog: system_catalog.as_ref(),
                },
                source,
                machine,
            )
        }
    };
    let upward_input = match &settings {
        CliPlatesSettings::RetainedRefresh(refresh) => UpwardMachineInput::RetainedRefresh(refresh),
        _ if catalog.is_some() => UpwardMachineInput::Embedded,
        _ => UpwardMachineInput::FetchOriginal(machine_full.as_deref()),
    };
    let mut upward_report = Vec::new();
    let mut downward_report = Vec::new();
    let context = crate::custom_gcodes::load(
        context,
        args.actions.load_custom_gcodes.as_deref(),
        &result_path,
        selection.saturating_sub(1).max(0),
    )?;
    let targets = crate::downward::load(args.actions, &result_path)?;
    let mut completed = Vec::new();
    let mut timer = crate::direct_stl::time_limit::SliceTimer::start(args.time_limit);
    let mut publish_failure = None;
    let mut time_limit_failure = false;
    let mut warning_prefix_len = 0;
    let diagnostics = RefCell::new(args.diagnostics);
    let mut log_validation_warning = |warning: &str| {
        if let Some(log) = diagnostics.borrow_mut().as_deref_mut() {
            log.warning(format_args!("got warnings: {warning}"));
        }
    };
    let no_check = args.no_check;
    let strict = args.strict;
    let request = CliPlatesRequest {
        selection,
        filename,
        settings,
        overrides,
        orient: args.orient,
        upward: CliUpwardMachine {
            source,
            input: upward_input,
            report: &mut upward_report,
        },
    };
    let metadata = GenerationMetadata::default();
    let context = context
        .with_downward_check(&targets, &mut downward_report)
        .with_validation_warning(&mut log_validation_warning);
    let sink_error: Rc<RefCell<Option<io::Error>>> = Rc::new(RefCell::new(None));
    let make_sink = |plate, _report: &ares_core::SlicedPlate| {
        Ok(match directory {
            Some(directory) => crate::gcode_file_sink::PlateSink::File(
                crate::gcode_file_sink::AtomicFileSink::new_with_parent(
                    directory.join(format!("plate_{plate}.gcode")),
                    Some(Rc::clone(&sink_error)),
                ),
            ),
            None => crate::gcode_file_sink::PlateSink::Discard,
        })
    };
    let on_complete =
        |plate, sink: crate::gcode_file_sink::PlateSink, report: &ares_core::SlicedPlate| {
            let warning_failure = diagnostics.borrow_mut().as_deref_mut().map_or_else(
                || {
                    crate::failure::slicing::critical_failure(
                        #[cfg(target_os = "linux")]
                        &result_path,
                        plate,
                        report,
                    )
                    .map(|(failure, index)| {
                        warning_prefix_len = index;
                        failure
                    })
                },
                |diagnostics| {
                    crate::failure::slicing::check_direct(
                        (diagnostics, no_check, strict),
                        #[cfg(target_os = "linux")]
                        &result_path,
                        (plate, report),
                        &[],
                    )
                    .err()
                },
            );
            if let Some(failure) = warning_failure {
                publish_failure = Some(failure);
                return Err(SliceError::InvalidInput(
                    "plate failed slicing admission".to_owned(),
                ));
            }
            if let Err(error) = sink.commit() {
                publish_failure = Some(CliFailure::slice_export_error(
                    #[cfg(target_os = "linux")]
                    &result_path,
                    #[cfg(target_os = "linux")]
                    plate,
                    error,
                ));
                return Err(SliceError::InvalidInput("cannot export G-code".to_owned()));
            }
            completed.push((plate, report.clone()));
            time_limit::publish(time_limit::PublishState {
                timer: &mut timer,
                limit: args.time_limit,
                output: &result_path,
                diagnostics: &diagnostics,
                completed: &mut completed,
                time_limit_failure: &mut time_limit_failure,
                publish_failure: &mut publish_failure,
            })?;
            Ok(())
        };
    let result =
        admitted.slice_plates_to_sink(request, metadata, context, (make_sink, on_complete));
    if let Err(mut error) = result {
        let diagnostics = diagnostics.into_inner();
        if publish_failure.is_none()
            && let Some(io_error) = sink_error.borrow_mut().take()
        {
            publish_failure = Some(CliFailure::slice_export_error(
                #[cfg(target_os = "linux")]
                &result_path,
                #[cfg(target_os = "linux")]
                error.plate,
                io_error,
            ));
        }
        #[cfg(target_os = "linux")]
        let mut diagnostics = diagnostics;
        #[cfg(target_os = "linux")]
        let conflict_failure = match &error.kind {
            CliPlateFailureKind::Slice(reason) => diagnostics.as_mut().and_then(|diagnostics| {
                crate::failure::slicing::path_conflict(
                    reason,
                    diagnostics,
                    &result_path,
                    error.plate,
                    &error.report,
                )
            }),
            CliPlateFailureKind::Selection => None,
        };
        #[cfg(not(target_os = "linux"))]
        let conflict_failure = None;
        let reported_failure = conflict_failure.is_some() || publish_failure.is_some();
        let failure = conflict_failure
            .or(publish_failure)
            .unwrap_or_else(|| match error.kind {
                CliPlateFailureKind::Selection => CliFailure::invalid_slice_selection(
                    #[cfg(target_os = "linux")]
                    &result_path,
                ),
                CliPlateFailureKind::Slice(reason) => {
                    let plate = error.plate;
                    if matches!(reason.as_ref(), SliceError::CustomGCode { .. })
                        && let Some(diagnostics) = diagnostics
                    {
                        diagnostics.error(format_args!(
                            "found slicing or export error for partplate {plate}"
                        ));
                    }
                    slice_error_to_failure(
                        *reason,
                        &result_path,
                        #[cfg(target_os = "linux")]
                        plate,
                    )
                }
            })
            .with_upward_report(upward_report)
            .with_downward_report(downward_report);
        if reported_failure {
            // Direct admission already attached its consumed warnings to the failure.
            error.report.warnings.truncate(warning_prefix_len);
        }
        #[cfg(target_os = "linux")]
        let failure = if time_limit_failure {
            failure
        } else {
            failure.with_plate_batch(error.plate, *error.report, completed)
        };
        return Err(failure);
    }
    #[cfg(target_os = "linux")]
    crate::result_json::write_plate_batch(
        &result_path,
        (selection as u32, false),
        warnings.take(),
        (&upward_report, &downward_report),
        &completed,
    );
    Ok(())
}

pub(super) fn output_directory(args: &SliceArgs) -> Option<&Path> {
    args.outputdir
        .as_deref()
        .filter(|path| !path.as_os_str().is_empty())
}

pub(super) fn sources_for_slice<'a>(
    datadir: Option<&Path>,
    files: impl Iterator<Item = LoadSettingsFile<'a>>,
    output: &Path,
    #[cfg(target_os = "linux")] plate: u32,
) -> Result<ares_core::LoadedPresetSources, CliFailure> {
    crate::preset_sources::load(datadir, files).map_err(|error| {
        match error.downcast::<SliceError>() {
            Ok(error) => slice_error_to_failure(
                *error,
                output,
                #[cfg(target_os = "linux")]
                plate,
            ),
            Err(error) => CliFailure::config_file_error(
                #[cfg(target_os = "linux")]
                output,
                format!("{error}\n"),
            ),
        }
    })
}
