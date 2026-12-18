use crate::{
    args::{DirectSliceArgs, SliceArgs},
    diagnostics, direct_stl, export_stl,
    failure::CliFailure,
    hub_ams,
    positional_warnings::PositionalWarnings,
    run_slice,
};

pub(super) async fn run_slice_command(
    args: &SliceArgs,
    warnings: &mut PositionalWarnings,
) -> Result<(), CliFailure> {
    hub_ams::validate(args)?;
    if !export_stl::requested(args) {
        return run_slice(args, warnings).await;
    }
    // The slice subcommand has no diagnostic options, matching its plate path.
    let mut diagnostics = diagnostics::DiagnosticLog::silent();
    if args.selection.is_none() {
        return export_stl::run(args, &mut diagnostics, true);
    }
    if args.export_stl_before_slice {
        export_stl::run(args, &mut diagnostics, false)?;
        return run_slice(args, warnings).await;
    }
    run_slice(args, warnings).await?;
    export_stl::run(args, &mut diagnostics, false)
}

pub(super) async fn run_direct_export_stl_slice(
    direct: &mut DirectSliceArgs,
    order: (bool, bool),
    warnings: &mut PositionalWarnings,
) -> Result<(), CliFailure> {
    if direct.export_stl_before_slice {
        export_stl::run_direct_with_report(direct, false)?;
        return direct_stl::run(direct, order.0, order.1, warnings).await;
    }
    direct_stl::run(direct, order.0, order.1, warnings).await?;
    export_stl::run_direct_with_report(direct, false)
}
