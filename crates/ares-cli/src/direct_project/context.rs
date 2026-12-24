use ares_core::{ProcessedGCode, SlicerContext};

use crate::gcode_file_sink::PlateSink;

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
        .with_no_check(args.slice_no_check())
        .with_cli_arrange_rotations(args.arrange.allow_rotations)
        .with_cli_allow_multicolor_oneplate(args.arrange.allow_multicolor_oneplate)
        .with_slicedata_capture(args.slice_export_slicedata().is_some())
        .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic);
    #[cfg(target_os = "linux")]
    let context = context.with_cli_warning_admission(args.strict_enabled());
    context
}

pub(super) enum DirectOutcome<'a> {
    Buffered(ProcessedGCode),
    Streamed(ares_core::StreamedGCode, PlateSink<'a>),
    ReportOnly,
}

#[cfg(target_os = "linux")]
pub(super) fn write_success(
    args: &DirectSliceArgs,
    output: &std::path::Path,
    (plate, sliced_plate): (u32, ares_core::SlicedPlate),
    (upward_machines, downward_machines): (&[String], &[String]),
    (warnings, report_only): (&mut crate::PositionalWarnings, bool),
) {
    let success = crate::result_json::Success {
        strict_mode: args.strict_enabled(),
        output,
        plate,
        plate_index: plate,
        sliced_plate,
        upward_machines,
        downward_machines,
    };
    if report_only {
        success.write_report_only(warnings.take());
    } else {
        success.write(warnings.take());
    }
}

pub(super) fn take_diagnostics(
    diagnostics: &mut crate::diagnostics::DiagnosticLog,
) -> crate::diagnostics::DiagnosticLog {
    std::mem::replace(diagnostics, crate::diagnostics::DiagnosticLog::silent())
}
