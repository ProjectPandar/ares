use crate::{CliFailure, SliceArgs, args::DirectSliceArgs};

pub(crate) fn requested(args: &SliceArgs) -> bool {
    args.export_stl.is_some() || args.export_stls.is_some() || args.repair.is_some()
}

pub(crate) fn run_direct(args: &mut DirectSliceArgs) -> Result<(), CliFailure> {
    #[cfg(target_os = "linux")]
    let pipe = args
        .selection
        .is_none()
        .then(|| crate::progress_pipe::ProgressPipe::start_project(args));
    let result = super::run_direct_with_report(args, true);
    #[cfg(target_os = "linux")]
    if result.is_ok()
        && let Some(pipe) = pipe
    {
        pipe.loading_finished();
        pipe.finish_project();
    }
    result
}
