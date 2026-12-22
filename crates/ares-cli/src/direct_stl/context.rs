use ares_core::SlicerContext;

use crate::args::DirectSliceArgs;

pub(super) fn base<'a>(args: &DirectSliceArgs) -> SlicerContext<'a> {
    SlicerContext::new(0)
        .with_max_triangle_count(args.mtcpp.unwrap_or_default())
        .with_no_check(args.no_check)
        .with_allow_mix_temp(args.allow_mix_temp)
        .with_slicedata_capture(args.export_slicedata.is_some())
        .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic)
}
