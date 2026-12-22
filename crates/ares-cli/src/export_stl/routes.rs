use crate::{CliFailure, SliceArgs, args::DirectSliceArgs};

pub(crate) fn requested(args: &SliceArgs) -> bool {
    args.export_stl.is_some() || args.export_stls.is_some() || args.repair.is_some()
}

pub(crate) fn run_direct(args: &mut DirectSliceArgs) -> Result<(), CliFailure> {
    super::run_direct_with_report(args, true)
}
