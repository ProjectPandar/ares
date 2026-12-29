use crate::{
    args::{Action, DirectSliceArgs},
    failure::{CliFailure, slicedata::SliceOutcome},
    first_3mf::Admission,
    positional_warnings::PositionalWarnings,
};

use super::{failure::is_saved_3mf, masked::Masked};

pub(super) async fn slice_action(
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

pub(super) async fn export_settings_action(
    args: &mut DirectSliceArgs,
    warnings: &mut PositionalWarnings,
    admission: &mut Admission,
    slice_ran: bool,
    pipe: &crate::progress_pipe::ProgressPipe,
) -> Result<(), CliFailure> {
    let destination = args.export_settings.clone().unwrap();
    if is_saved_3mf(args) {
        let overrides = crate::preset_sources::take_cli_config_overrides(args)?;
        let input = args.inputs[0].clone();
        let masked = Masked::take(args);
        args.selection = masked.selection;
        let result = crate::settings_export::run(
            (&input, &destination),
            args,
            &overrides,
            (warnings, !slice_ran, pipe),
            admission,
        );
        masked.restore(args);
        return result;
    }
    let masked = Masked::take(args);
    args.selection = masked.selection;
    args.export_settings = Some(destination);
    args.export_settings_after_slice = slice_ran;
    let result = crate::direct_stl::run(args, warnings, admission, pipe, !slice_ran)
        .await
        .map(|_| ());
    args.export_settings_after_slice = false;
    masked.restore(args);
    result
}

pub(super) async fn export_stl_action(
    args: &mut DirectSliceArgs,
    action: Action,
    warnings: &mut PositionalWarnings,
    admission: &mut Admission,
    slice_ran: bool,
) -> Result<(), CliFailure> {
    let masked = Masked::take(args);
    args.selection = masked.selection;
    match action {
        Action::ExportStl => args.export_stl = true,
        Action::ExportStls => args.export_stls = masked.export_stls.clone(),
        _ => unreachable!(),
    }
    let result = crate::export_stl::run_direct_with_report(args, !slice_ran, warnings, admission);
    masked.restore(args);
    result
}

pub(super) async fn export_3mf_action(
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
