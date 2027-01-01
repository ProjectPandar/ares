use std::path::Path;

mod checks;
mod failure;
mod masked;
mod passive;
mod preflight;
mod report;
use checks::{precheck_inputs_supported, with_last_slice};
use failure::{conflict_failure, is_saved_3mf};
pub(super) use failure::{invalid, report_path};
use report::{write_deferred_slice_success, write_success};

use crate::{
    args::{Action, DirectSliceArgs},
    failure::{CliFailure, slicedata::SliceOutcome},
    first_3mf::Admission,
    positional_warnings::PositionalWarnings,
};

mod actions;
use actions::{export_3mf_action, export_settings_action, export_stl_action, slice_action};

async fn run_actions(
    mut direct: DirectSliceArgs,
    warnings: &mut PositionalWarnings,
    admission: &mut Admission,
    pipe: &crate::progress_pipe::ProgressPipe,
) -> Result<(), CliFailure> {
    if direct.load_assemble_list.is_some() {
        return crate::assembly::run_direct_list(direct).await;
    }
    if direct.assemble
        && let Err(error) = crate::direct_stl::assemble::validate(&direct)
    {
        if !direct.inputs.is_empty() {
            direct.diagnostics.error(format_args!("{error}"));
        }
        #[cfg(target_os = "linux")]
        let destination = direct
            .outputdir
            .as_deref()
            .map(|directory| directory.join("plate_1.gcode"));
        let failure = CliFailure::assembly(
            error,
            #[cfg(target_os = "linux")]
            destination.as_deref().unwrap_or(Path::new("")),
        );
        if direct.inputs.is_empty() {
            return Err(failure);
        }
        return Err(failure.with_stderr(String::new()));
    }
    let actions: Vec<Action> = direct.actions.ordered().collect();
    if actions.is_empty() && direct.project_actions.downward_check {
        return crate::downward::check_standalone(
            &direct,
            &report_path(&direct),
            admission,
            warnings,
        );
    }
    if direct.strict_only_route() {
        return crate::strict_only::run(&mut direct, admission);
    }
    if direct.inspect_mesh.is_some() {
        return crate::mesh_inspect::run(direct, admission);
    }
    if direct.inspect_paint.is_some() {
        return crate::paint_inspect::run(direct, admission);
    }
    let actions: Vec<Action> = direct.actions.ordered().collect();
    if (direct.export_stl || direct.export_stls.is_some()) && !direct.inputs.is_empty() {
        let outputdir = direct
            .outputdir
            .as_deref()
            .unwrap_or_else(|| Path::new("."));
        crate::export_stl::reject_unloadable_inputs(&direct.inputs, outputdir)?;
    }
    let passive_actions = passive::only(&actions);
    let checkable = [
        Action::Help,
        Action::Info,
        Action::ExportSettings,
        Action::ExportStl,
        Action::ExportStls,
        Action::Slice,
        Action::Export3mf,
    ];
    let first = actions
        .iter()
        .find(|action| checkable.contains(action) && **action != Action::Export3mf);
    if !direct.inputs.is_empty()
        && checkable
            .iter()
            .filter(|action| direct.actions.contains(**action))
            .count()
            >= 2
        && first != Some(&Action::Slice)
        && (direct.actions.contains(Action::Slice) || precheck_inputs_supported(&direct))
    {
        direct.cli_precheck = true;
        let result = slice_action(&mut direct, warnings, admission, pipe).await;
        direct.cli_precheck = false;
        result?;
        crate::orientation::seal();
        direct.diagnostics.set_loading_reported();
    }
    let defer_slice_to_export_3mf = !direct.assemble
        && actions.contains(&Action::Export3mf)
        && !(actions.contains(&Action::ExportSlicedata)
            && actions.contains(&Action::LoadSlicedata))
        && !(actions.contains(&Action::LoadSlicedata)
            && direct.repetitions.is_some_and(|count| count > 1));
    let combined_at_slice = defer_slice_to_export_3mf && actions.contains(&Action::Slice);
    let mut slice_ran = false;
    let mut last_slice: Option<SliceOutcome> = None;
    let mut report_written = false;
    let mut export_3mf = false;
    let mut pending_3mf_failure = None;
    let mut upward = Vec::new();
    let mut downward = Vec::new();
    let mut load_seen = false;
    let mut export_seen = false;
    for action in actions {
        match action {
            Action::Help => {
                let saved_slice_all = direct.selection == Some(0)
                    && admission
                        .project()
                        .is_some_and(|project| !project.is_plain_3mf());
                let amf_plate = matches!(direct.selection, Some(plate) if plate > 0)
                    && direct
                        .inputs
                        .iter()
                        .any(|input| crate::input_extension(input).as_deref() == Some("amf"));
                if !saved_slice_all
                    && !amf_plate
                    && (!matches!(direct.selection, Some(plate) if plate > 0)
                        || direct
                            .inputs
                            .iter()
                            .all(|input| crate::input_extension(input).as_deref() != Some("3mf")))
                {
                    let report = report_path(&direct);
                    crate::direct_stl::repetitions::admit(&mut direct, &report)?;
                }
                crate::args::print_help();
            }
            Action::Info => {
                let (report, downward_report) =
                    crate::cli_info::print_info_only(&mut direct, warnings, admission)
                        .map_err(|failure| with_last_slice(&last_slice, failure))?;
                crate::orientation::seal();
                if upward.is_empty() {
                    upward = report;
                }
                if downward.is_empty() {
                    downward = downward_report;
                }
            }
            Action::ExportSettings => {
                export_settings_action(&mut direct, warnings, admission, slice_ran, pipe)
                    .await
                    .map_err(|failure| with_last_slice(&last_slice, failure))?;
                crate::orientation::seal();
                report_written |= !slice_ran;
            }
            Action::ExportStl | Action::ExportStls => {
                export_stl_action(&mut direct, action, warnings, admission, slice_ran)
                    .await
                    .map_err(|failure| with_last_slice(&last_slice, failure))?;
                crate::orientation::seal();
                report_written |= !slice_ran;
            }
            Action::Export3mf => {
                if !combined_at_slice {
                    export_3mf = true;
                }
            }
            Action::ExportSlicedata => {
                if load_seen {
                    return Err(conflict_failure(
                        &mut direct,
                        admission,
                        last_slice.as_ref(),
                        warnings,
                    ));
                }
                export_seen = true;
            }
            Action::LoadSlicedata => {
                if export_seen {
                    direct.diagnostics.error(format_args!(
                        "should not set load_slicedata and export_slicedata together."
                    ));
                    return Err(conflict_failure(
                        &mut direct,
                        admission,
                        last_slice.as_ref(),
                        warnings,
                    ));
                }
                if direct.repetitions.is_some_and(|count| count > 1) {
                    direct.diagnostics.error(format_args!(
                        "should not set load_slicedata when set repetitions."
                    ));
                    return Err(conflict_failure(
                        &mut direct,
                        admission,
                        last_slice.as_ref(),
                        warnings,
                    ));
                }
                direct.diagnostics.log_pending_load_slicedata_shrink();
                load_seen = true;
            }
            Action::Slice if combined_at_slice => {
                match export_3mf_action(&mut direct, warnings, admission, pipe).await {
                    Err(failure) if failure.is_3mf_write_failure() => {
                        pending_3mf_failure = Some(failure);
                    }
                    written => {
                        written?;
                        report_written = true;
                    }
                }
                slice_ran = true;
                crate::orientation::seal();
                direct.diagnostics.set_loading_reported();
            }
            Action::Slice if defer_slice_to_export_3mf => {}
            Action::Slice => {
                let outcome = slice_action(&mut direct, warnings, admission, pipe).await?;
                report_written = outcome.as_ref().is_none_or(|slice| slice.report_written);
                last_slice = outcome;
                crate::orientation::seal();
                direct.diagnostics.set_loading_reported();
                slice_ran = true;
            }
            Action::Uptodate
            | Action::LoadDefaultFila
            | Action::MinSave
            | Action::Mtcpp
            | Action::Mstpp
            | Action::NoCheck
            | Action::Strict
            | Action::NormativeCheck
            | Action::Pipe => {}
            Action::InspectMesh | Action::InspectPaint => unreachable!(),
        }
    }
    if export_3mf {
        export_3mf_action(&mut direct, warnings, admission, pipe)
            .await
            .map_err(|failure| with_last_slice(&last_slice, failure))?;
        report_written = true;
    }
    if passive_actions && !slice_ran && !report_written && !direct.inputs.is_empty() {
        upward = passive::load(&mut direct, admission)?;
    }
    if let Some(failure) = pending_3mf_failure {
        return Err(failure);
    }
    if !report_written && slice_ran {
        write_deferred_slice_success(&direct, last_slice.as_ref(), warnings);
    } else if !report_written {
        if upward.is_empty() && is_saved_3mf(&direct) {
            upward = crate::compatible_machine::admitted_upward(admission)?;
        }
        write_success(&direct, &upward, &downward, warnings);
    }
    Ok(())
}

pub(super) async fn run(
    mut direct: DirectSliceArgs,
    warnings: &mut PositionalWarnings,
    admission: &mut Admission,
) -> Result<(), CliFailure> {
    preflight::export_settings_stdout(&direct)?;
    let actions: Vec<Action> = direct.actions.ordered().collect();
    if actions.is_empty()
        && direct.load_assemble_list.is_none()
        && !direct.project_actions.downward_check
    {
        eprintln!("Neither DISPLAY nor a Wayland socket found, GUI mode not available.\n");
        crate::args::print_help();
        std::process::exit(1);
    }
    direct.reject_metadata_mismatch();
    let report = report_path(&direct);
    crate::assembly::check_direct_list_conflict(&mut direct, &report)?;
    direct.diagnostics.startup_version();
    let pipe = crate::progress_pipe::ProgressPipe::start_project(&direct);
    *admission = crate::first_3mf::admit_direct(&mut direct, warnings)?;
    admission.record_warnings(&report, warnings);
    let cad_input = direct.inputs.iter().any(|input| {
        crate::input_extension(input)
            .as_deref()
            .is_some_and(crate::is_cad_extension)
    });
    let negative_selection = direct.selection.is_some_and(|selection| selection < 0);
    if !cad_input
        && (negative_selection
            || (admission.project().is_none()
                && direct.saved_transform.invalid_scale_ratio().is_some()))
    {
        if direct.uptodate && direct.load_settings.is_none() {
            direct.diagnostics.variant_misses(None, (&[], None));
        }
        direct.diagnostics.log_cli_palette_diagnostics(
            crate::diagnostics::CliPaletteDiagnostics {
                settings: &[],
                filaments: &[],
                loaded_sources: None,
                report: &report,
            },
            &direct.print_overrides,
        )?;
        if let Some(ratio) = direct.saved_transform.invalid_scale_ratio() {
            direct
                .diagnostics
                .error(format_args!("Invalid params:invalid scale ratio {ratio}"));
            return Err(CliFailure::invalid_parameters(
                #[cfg(target_os = "linux")]
                &report,
                String::new(),
            ));
        }
        if let Some(selection) = direct.selection.filter(|&selection| selection < 0) {
            direct.diagnostics.invalid_plate_selection(selection, 1);
            let mut failure = CliFailure::invalid_slice_selection(
                #[cfg(target_os = "linux")]
                &report,
            );
            if let Some(source) = admission
                .project()
                .and_then(|project| project.upward_source().ok().flatten())
                && let Ok(upward) = source.select(ares_core::UpwardMachineInput::Embedded)
            {
                failure = failure.with_upward_report(upward);
            }
            return Err(failure);
        }
    }
    let overrides = if admission.project().is_some()
        && (direct.load_settings.is_some() || direct.load_filaments.is_some())
    {
        Some(crate::preset_sources::take_cli_config_overrides(
            &mut direct,
        )?)
    } else {
        None
    };
    preflight::loading(
        &mut direct,
        &report,
        warnings,
        admission,
        overrides.as_ref(),
    )?;
    warnings.seal();
    pipe.loading_finished();
    let result = run_actions(direct, warnings, admission, &pipe).await;
    if result.is_ok() {
        pipe.finish_project();
    }
    result
}
