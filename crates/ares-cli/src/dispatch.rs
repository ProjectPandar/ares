#[cfg(target_os = "linux")]
use std::path::Path;

mod masked;
pub(crate) mod phase;
mod preflight;
use masked::Masked;
use preflight::{invalid, is_saved_3mf, report_path, write_success};

use crate::{
    args::{Action, DirectSliceArgs},
    failure::{CliFailure, slicedata::SliceOutcome},
    first_3mf::Admission,
    positional_warnings::PositionalWarnings,
};

fn conflict_failure(
    args: &mut DirectSliceArgs,
    admission: &Admission,
    outcome: Option<&SliceOutcome>,
) -> CliFailure {
    if let Some(outcome) = outcome {
        CliFailure::slicedata_conflict_after_slice(
            #[cfg(target_os = "linux")]
            &report_path(args),
            outcome,
        )
    } else {
        let report = report_path(args);
        let (upward, downward) = if is_saved_3mf(args) {
            preflight::saved_conflict_reports(args, admission, &report)
        } else {
            (Vec::new(), Vec::new())
        };
        invalid(args, String::new())
            .with_upward_report(upward)
            .with_downward_report(downward)
    }
}

async fn slice_action(
    args: &mut DirectSliceArgs,
    warnings: &mut PositionalWarnings,
    admission: &mut Admission,
    pipe: &crate::progress_pipe::ProgressPipe,
) -> Result<Option<SliceOutcome>, CliFailure> {
    let masked = Masked::take(args);
    args.selection = masked.selection;
    args.export_slicedata = masked.export_slicedata.clone();
    args.load_slicedata = masked.load_slicedata.clone();
    let result = crate::direct_stl::run(args, warnings, admission, pipe, true).await;
    masked.restore(args);
    result
}

async fn export_settings_action(
    args: &mut DirectSliceArgs,
    warnings: &mut PositionalWarnings,
    admission: &mut Admission,
    slice_ran: bool,
    pipe: &crate::progress_pipe::ProgressPipe,
) -> Result<(), CliFailure> {
    let destination = args.export_settings.clone().unwrap();
    let log = slice_ran.then(|| {
        std::mem::replace(
            &mut args.diagnostics,
            crate::diagnostics::DiagnosticLog::silent(),
        )
    });
    let result = if is_saved_3mf(args) {
        let overrides = crate::preset_sources::take_cli_config_overrides(args)?;
        let input = args.inputs[0].clone();
        let masked = Masked::take(args);
        let result = crate::settings_export::run(
            (&input, &destination),
            args,
            &overrides,
            (warnings, !slice_ran, pipe),
            admission,
        );
        masked.restore(args);
        result
    } else {
        let masked = Masked::take(args);
        args.export_settings = Some(destination);
        let result = crate::direct_stl::run(args, warnings, admission, pipe, !slice_ran)
            .await
            .map(|_| ());
        masked.restore(args);
        result
    };
    if let Some(log) = log {
        args.diagnostics = log;
    }
    result
}

async fn export_stl_action(
    args: &mut DirectSliceArgs,
    action: Action,
    warnings: &mut PositionalWarnings,
    admission: &mut Admission,
    slice_ran: bool,
) -> Result<(), CliFailure> {
    let masked = Masked::take(args);
    match action {
        Action::ExportStl => args.export_stl = true,
        Action::ExportStls => args.export_stls = masked.export_stls.clone(),
        _ => unreachable!(),
    }
    let result = crate::export_stl::run_direct_with_report(args, !slice_ran, warnings, admission);
    masked.restore(args);
    result
}

async fn export_3mf_action(
    args: &mut DirectSliceArgs,
    warnings: &mut PositionalWarnings,
    admission: &mut Admission,
    pipe: &crate::progress_pipe::ProgressPipe,
) -> Result<(), CliFailure> {
    let output = args.export_3mf.clone().unwrap();
    let masked = Masked::take(args);
    args.selection = masked.selection;
    args.export_3mf = Some(output.clone());
    args.export_slicedata = masked.export_slicedata.clone();
    args.load_slicedata = masked.load_slicedata.clone();
    let result = crate::export_3mf::run_direct(args, &output, warnings, admission, pipe).await;
    masked.restore(args);
    result
}

fn nonempty_report(current: Vec<String>, report: Vec<String>) -> Vec<String> {
    if current.is_empty() { report } else { current }
}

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
    let defer_slice_to_export_3mf = !direct.assemble
        && actions.contains(&Action::Export3mf)
        && !(actions.contains(&Action::ExportSlicedata)
            && actions.contains(&Action::LoadSlicedata))
        && !(actions.contains(&Action::LoadSlicedata)
            && direct.repetitions.is_some_and(|count| count > 1));
    let slice_position = actions.iter().position(|action| *action == Action::Slice);
    let has_front_action = slice_position.is_some_and(|position| {
        actions[..position].iter().any(|action| {
            matches!(
                action,
                Action::Help
                    | Action::Info
                    | Action::ExportSettings
                    | Action::ExportStl
                    | Action::ExportStls
            )
        })
    });
    let pre_run_slice = !defer_slice_to_export_3mf && has_front_action;
    let mut slice_ran = false;
    let mut last_slice: Option<SliceOutcome> = None;
    let mut report_written = false;
    let mut export_3mf = false;
    let mut upward = Vec::new();
    let mut load_seen = false;
    let mut export_seen = false;
    let mut skip_slice = false;
    let mut pending_failure = None;
    if pre_run_slice {
        phase::reset();
        match slice_action(&mut direct, warnings, admission, pipe).await {
            Ok(outcome) => {
                slice_ran = true;
                last_slice = outcome;
                report_written = true;
                skip_slice = true;
            }
            Err(failure) => {
                if phase::is_pre_loop_failure(&failure) {
                    return Err(failure);
                }
                pending_failure = Some(failure);
                skip_slice = true;
            }
        }
    }
    if let Some(failure) = pending_failure {
        let position = slice_position.expect("slice position exists when pre-running slice");
        for action in &actions[..position] {
            match action {
                Action::Help => crate::args::print_help(),
                Action::Info => {
                    let report =
                        crate::cli_info::print_info_only(&mut direct, warnings, admission)?;
                    crate::orientation::seal();
                    upward = nonempty_report(upward, report);
                }
                Action::ExportSettings => {
                    export_settings_action(&mut direct, warnings, admission, slice_ran, pipe)
                        .await?;
                    crate::orientation::seal();
                }
                Action::ExportStl | Action::ExportStls => {
                    export_stl_action(&mut direct, *action, warnings, admission, slice_ran).await?;
                    crate::orientation::seal();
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
                Action::Export3mf
                | Action::ExportSlicedata
                | Action::LoadSlicedata
                | Action::Slice => {}
                Action::InspectMesh | Action::InspectPaint => unreachable!(),
            }
        }
        return Err(failure);
    }
    let mut combined_export_3mf = false;
    for action in actions {
        if action == Action::Slice && skip_slice {
            continue;
        }
        if defer_slice_to_export_3mf && matches!(action, Action::Slice | Action::Export3mf) {
            if !combined_export_3mf {
                export_3mf_action(&mut direct, warnings, admission, pipe).await?;
                slice_ran = true;
                report_written = true;
                combined_export_3mf = true;
            }
            continue;
        }
        match action {
            Action::Help => crate::args::print_help(),
            Action::Info => {
                let report = crate::cli_info::print_info_only(&mut direct, warnings, admission)?;
                crate::orientation::seal();
                if upward.is_empty() {
                    upward = report;
                }
            }
            Action::ExportSettings => {
                export_settings_action(&mut direct, warnings, admission, slice_ran, pipe).await?;
                crate::orientation::seal();
                report_written |= !slice_ran;
            }
            Action::ExportStl | Action::ExportStls => {
                export_stl_action(&mut direct, action, warnings, admission, slice_ran).await?;
                crate::orientation::seal();
                report_written |= !slice_ran;
            }
            Action::Export3mf => export_3mf = true,
            Action::ExportSlicedata => {
                if load_seen {
                    return Err(conflict_failure(
                        &mut direct,
                        admission,
                        last_slice.as_ref(),
                    ));
                }
                export_seen = true;
            }
            Action::LoadSlicedata => {
                if export_seen || direct.repetitions.is_some_and(|count| count > 1) {
                    return Err(conflict_failure(
                        &mut direct,
                        admission,
                        last_slice.as_ref(),
                    ));
                }
                load_seen = true;
            }
            Action::Slice => {
                if !defer_slice_to_export_3mf {
                    last_slice = slice_action(&mut direct, warnings, admission, pipe).await?;
                    crate::orientation::seal();
                    slice_ran = true;
                    report_written = true;
                }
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
        export_3mf_action(&mut direct, warnings, admission, pipe).await?;
        report_written = true;
    }
    if !report_written {
        write_success(&direct, &upward, warnings);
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
    if actions.is_empty() && !direct.assemble && direct.load_assemble_list.is_none() {
        eprintln!("Neither DISPLAY nor WAYLAND_DISPLAY set, GUI mode not available.\n");
        crate::args::print_help();
        std::process::exit(1);
    }
    direct.reject_metadata_mismatch();
    let report = report_path(&direct);
    crate::assembly::check_direct_list_conflict(&mut direct, &report)?;
    direct.diagnostics.startup_version();
    let pipe = crate::progress_pipe::ProgressPipe::start_project(&direct);
    *admission = crate::first_3mf::admit_direct(&mut direct)?;
    admission.record_warnings(&report, warnings);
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
    let saved_slice_all = direct.selection == Some(0)
        && admission
            .project()
            .is_some_and(|project| !project.is_plain_3mf());
    if !saved_slice_all
        && (!matches!(direct.selection, Some(plate) if plate > 0)
            || direct
                .inputs
                .iter()
                .all(|input| crate::input_extension(input).as_deref() != Some("3mf")))
    {
        crate::direct_stl::repetitions::admit(&mut direct, &report)?;
    }
    let result = run_actions(direct, warnings, admission, &pipe).await;
    if result.is_ok() {
        pipe.finish_project();
    }
    result
}
