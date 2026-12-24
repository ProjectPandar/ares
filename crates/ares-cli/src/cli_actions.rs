use crate::{
    args::{Action, SliceArgs},
    diagnostics, export_stl,
    failure::CliFailure,
    hub_ams,
    positional_warnings::PositionalWarnings,
    slice_command::run as run_slice,
};

pub(super) async fn run_slice_command(
    args: &SliceArgs,
    warnings: &mut PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    hub_ams::validate(args)?;
    if !export_stl::requested(args) {
        return run_slice(args, warnings, admission).await;
    }
    // The slice subcommand has no diagnostic options, matching its plate path.
    let mut diagnostics = diagnostics::DiagnosticLog::silent();
    if args.selection.is_none() {
        return export_stl::run(args, &mut diagnostics, true, warnings, admission);
    }
    if args.actions.before_slice(Action::ExportStl) {
        export_stl::run(args, &mut diagnostics, false, warnings, admission)?;
        return run_slice(args, warnings, admission).await;
    }
    run_slice(args, warnings, admission).await?;
    export_stl::run(args, &mut diagnostics, false, warnings, admission)
}
