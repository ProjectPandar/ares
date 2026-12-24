use ares_core::SlicerContext;

use crate::args::DirectSliceArgs;

pub(super) fn base<'a>(args: &DirectSliceArgs) -> SlicerContext<'a> {
    let resources_root = crate::installed_resources::resolve(None)
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    let context = args
        .project_actions
        .context(SlicerContext::new(0))
        .with_installed_resources(resources_root)
        .with_allow_mix_temp(args.allow_mix_temp)
        .with_max_triangle_count(args.mtcpp.unwrap_or_default())
        .with_cli_arrange_rotations(args.arrange.allow_rotations)
        .with_cli_allow_multicolor_oneplate(args.arrange.allow_multicolor_oneplate)
        .with_slicedata_capture(args.export_slicedata.is_some())
        .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic);
    #[cfg(target_os = "linux")]
    let context = context.with_cli_warning_admission(args.strict_enabled());
    context
}
