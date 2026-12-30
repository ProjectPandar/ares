use std::fs;

use ares_core::{Assembly, Placement};

use crate::{
    CliFailure, SliceArgs,
    preset_sources::{as_load_settings_files, read_preset_list, sources_for_slice},
    report_success, slice_error_to_failure,
    slice_plates::output_directory,
};

pub(super) struct SliceExecution {
    pub(super) placement: Placement,
    pub(super) no_check: bool,
    #[cfg(target_os = "linux")]
    pub(super) strict_mode: bool,
}

pub(super) async fn slice_loaded_assembly(
    assembly: &Assembly<'_>,
    args: &SliceArgs,
    execution: SliceExecution,
    diagnostics: &mut crate::diagnostics::DiagnosticLog,
) -> Result<(), CliFailure> {
    let SliceExecution {
        placement,
        no_check,
        #[cfg(target_os = "linux")]
        strict_mode,
    } = execution;
    #[cfg(target_os = "linux")]
    let strict = strict_mode;
    #[cfg(not(target_os = "linux"))]
    let strict = false;
    let outputdir = output_directory(args);
    let destination_path = outputdir.map(|directory| directory.join("plate_1.gcode"));
    let destination = destination_path.as_deref().unwrap_or_else(|| args.output());
    if let Some(archive) = assembly.archive() {
        crate::check_positional_project_version(archive.bytes, args.allow_newer_file, destination)?;
    }
    let plate_count = assembly.plate_count();
    let plate_ids: Vec<u32> = match args.selection {
        Some(selection) if selection < 0 => {
            diagnostics.invalid_plate_selection(selection, plate_count);
            return Err(CliFailure::invalid_parameters(
                #[cfg(target_os = "linux")]
                destination,
                String::new(),
            ));
        }
        // OrcaSlicer.cpp:6426,6510-6515: skip plates outside 1..=plate_count.
        Some(0) => (1..=plate_count as u32).collect(),
        Some(selection) if (selection as usize) <= plate_count => vec![selection as u32],
        Some(_) => Vec::new(),
        None => vec![args.plate.unwrap_or(1)],
    };
    #[cfg(target_os = "linux")]
    let report_plate = args
        .selection
        .map_or_else(|| args.plate.unwrap_or(1), |sel| sel.max(0) as u32);
    let upward_report = match assembly.archive() {
        Some(archive) => {
            let source =
                ares_core::UpwardMachineSource::from_project(archive.bytes).map_err(|error| {
                    slice_error_to_failure(
                        error,
                        destination,
                        #[cfg(target_os = "linux")]
                        report_plate,
                    )
                })?;
            match source {
                Some(source) => source
                    .select(ares_core::UpwardMachineInput::Embedded)
                    .map_err(|error| {
                        slice_error_to_failure(
                            error,
                            destination,
                            #[cfg(target_os = "linux")]
                            report_plate,
                        )
                    })?,
                None => Vec::new(),
            }
        }
        None => Vec::new(),
    };
    let settings_files = read_preset_list(args.load_settings.as_deref())?;
    let filament_files = read_preset_list(args.load_filaments.as_deref())?;
    let settings = as_load_settings_files(&settings_files);
    let filaments = as_load_settings_files(&filament_files);
    let loaded_sources =
        if placement == Placement::Arrange || !settings.is_empty() || !filaments.is_empty() {
            Some(sources_for_slice(
                args.datadir.as_deref(),
                (&settings, &filaments),
                None,
                destination,
                #[cfg(target_os = "linux")]
                0,
            )?)
        } else {
            None
        };
    let mut completed = Vec::new();
    let gcode = crate::diagnostics::GcodeRecorder::new(outputdir.map(std::path::Path::to_path_buf));
    let log_gcode = gcode.callback();
    for plate_id in plate_ids {
        let plate_dest = outputdir
            .map(|dir| dir.join(format!("plate_{plate_id}.gcode")))
            .unwrap_or_else(|| args.output().to_path_buf());
        let mut sliced_plate = ares_core::SlicedPlate::default();
        let mut progress = |status: &ares_core::SlicingStatus<'_>| {
            eprintln!("Percent {}: {}", status.percent, status.text)
        };
        let mut context = ares_core::SlicerContext::new(0)
            .with_allow_mix_temp(args.allow_mix_temp)
            .with_no_check(no_check)
            .with_cli_path_conflict_check()
            .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic)
            .with_gcode_diagnostic(&log_gcode);
        if args.progress {
            context.set_status_callback(&mut progress);
        }
        let output = ares_core::slice_assembly(
            assembly,
            ares_core::LoadSettingsSliceRequest {
                filename: assembly
                    .archive()
                    .map_or("Assembly", |archive| archive.path),
                settings: &settings,
                filaments: &filaments,
                catalog_json: None,
                loaded_sources: loaded_sources.as_ref(),
                uptodate: false,
                plate: if args.selection.is_some() {
                    Some(plate_id)
                } else {
                    args.plate
                },
                overrides: &args.print_overrides,
                placement,
                orient: false,
                sliced_plate: &mut sliced_plate,
            },
            ares_core::GenerationMetadata::default(),
            context,
        )
        .await
        .map_err(|mut error| {
            gcode.flush(diagnostics);
            diagnostics.prepare_slicing_output_parent(outputdir, &mut error);
            diagnostics.volume_error(plate_id, &error);
            let failure = if matches!(error, ares_core::SliceError::GcodePathConflict(_)) {
                crate::failure::plate::plate_failure(
                    error,
                    &plate_dest,
                    (plate_id, sliced_plate.clone(), completed.clone()),
                    (diagnostics, outputdir, None),
                    (no_check, strict),
                )
            } else {
                slice_error_to_failure(
                    error,
                    &plate_dest,
                    #[cfg(target_os = "linux")]
                    plate_id,
                )
            };
            failure.with_upward_report(upward_report.clone())
        })?;
        gcode.flush(diagnostics);
        if let Some(dir) = outputdir
            && !dir.exists()
        {
            fs::create_dir_all(dir)?;
        }
        if outputdir.is_none() {
            fs::write(&plate_dest, output)?;
        } else if let Err(error) =
            crate::gcode_file_sink::write_gcode(None, &plate_dest, &output, diagnostics)
        {
            let mut error = crate::gcode_file_sink::export_error(error, plate_id, &sliced_plate);
            diagnostics.prepare_slicing_output_parent(outputdir, &mut error);
            diagnostics.project_slice_error(outputdir, plate_id, &error);
            return Err(slice_error_to_failure(
                error,
                &plate_dest,
                #[cfg(target_os = "linux")]
                plate_id,
            )
            .with_upward_report(upward_report.clone()));
        }
        completed.push((plate_id, sliced_plate));
    }
    let input = assembly.archive();
    if args.selection.is_some() {
        let file = input.map_or("Assembly", |file| file.path);
        let substitutions = input.map_or_else(Vec::new, |file| crate::substitutions(file.bytes));
        eprint!(
            "{}",
            crate::failure::substitution_warnings(file, &substitutions)
        );
        #[cfg(target_os = "linux")]
        crate::result_json::write_plate_batch(
            destination,
            (args.selection.unwrap_or_default() as u32, strict_mode),
            crate::result_json::substitution_records(file, substitutions).collect(),
            (&upward_report, &[]),
            &completed,
        );
    } else if !completed.is_empty() {
        #[cfg(target_os = "linux")]
        let (plate_id, sliced_plate) = completed.into_iter().next().expect("non-empty plate batch");
        report_success(
            input.map_or("Assembly", |file| file.path),
            input.map_or_else(Vec::new, |file| crate::substitutions(file.bytes)),
            #[cfg(target_os = "linux")]
            crate::result_json::Success {
                strict_mode,
                output: destination,
                plate: plate_id,
                plate_index: args.plate.unwrap_or(0),
                sliced_plate,
                upward_machines: &upward_report,
                downward_machines: &[],
            },
        );
    }
    Ok(())
}
