use ares_core::{ProcessedGCode, SlicerContext};

use crate::gcode_file_sink::PlateSink;

use crate::args::DirectSliceArgs;

pub(super) fn base<'a>(args: &DirectSliceArgs) -> SlicerContext<'a> {
    let context = args
        .project_actions
        .context(SlicerContext::new(0))
        .with_allow_mix_temp(args.allow_mix_temp)
        .with_max_triangle_count(args.mtcpp.unwrap_or_default())
        .with_no_check(args.slice_no_check())
        .with_cli_arrange_rotations(args.arrange.allow_rotations)
        .with_cli_allow_multicolor_oneplate(args.arrange.allow_multicolor_oneplate)
        .with_cli_align_to_y_axis(args.arrange.align_to_y_axis)
        .with_slicedata_capture(args.slice_export_slicedata().is_some())
        .with_cli_precheck(args.cli_precheck)
        .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic)
        .with_orientation_diagnostic(&crate::orientation::print);
    #[cfg(target_os = "linux")]
    let context = context.with_cli_warning_admission(args.strict_enabled());
    context
}

pub(super) enum DirectOutcome<'a> {
    Buffered(ProcessedGCode),
    Streamed(ares_core::StreamedGCode, PlateSink<'a>),
    ReportOnly,
}

pub(super) fn take_diagnostics(
    diagnostics: &mut crate::diagnostics::DiagnosticLog,
) -> crate::diagnostics::DiagnosticLog {
    std::mem::replace(diagnostics, crate::diagnostics::DiagnosticLog::silent())
}
