use std::path::Path;

use ares_core::SlicerContext;

use crate::{args::DirectSliceArgs, failure::CliFailure};

pub(super) fn base<'a>(args: &DirectSliceArgs) -> SlicerContext<'a> {
    SlicerContext::new(0)
        .with_max_triangle_count(args.mtcpp.unwrap_or_default())
        .with_no_check(args.no_check)
        .with_allow_mix_temp(args.allow_mix_temp)
        .with_slicedata_capture(args.export_slicedata.is_some())
        .with_slicedata_load(crate::slice_cache::load_payload(
            args.load_slicedata.as_deref(),
        ))
        .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic)
}

pub(super) fn slicedata_admit(args: &DirectSliceArgs, output: &Path) -> Result<(), CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    if args.load_slicedata.is_some() && args.export_slicedata.is_some() {
        return Err(CliFailure::invalid_parameters(
            #[cfg(target_os = "linux")]
            output,
            String::new(),
        ));
    }
    if args.load_slicedata.is_some() && args.repetitions.is_some_and(|count| count > 1) {
        return Err(CliFailure::invalid_parameters(
            #[cfg(target_os = "linux")]
            output,
            String::new(),
        ));
    }
    Ok(())
}

pub(super) fn slicedata_load_only(output: &Path, strict_mode: bool) -> Result<(), CliFailure> {
    #[cfg(target_os = "linux")]
    crate::result_json::write_action_result(output, (0, "Success."), (0, strict_mode), &[], &[]);
    #[cfg(not(target_os = "linux"))]
    let _ = (output, strict_mode);
    Ok(())
}
