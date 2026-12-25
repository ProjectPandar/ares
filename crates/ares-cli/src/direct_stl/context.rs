use std::path::Path;

use ares_core::SlicerContext;

use crate::{args::DirectSliceArgs, failure::CliFailure};

pub(super) struct ValidationWarnings(std::cell::RefCell<Vec<String>>);

impl ValidationWarnings {
    pub(super) fn new() -> Self {
        Self(Default::default())
    }

    #[cfg(target_os = "linux")]
    pub(super) fn callback<'a>(
        &'a self,
        pipe: &'a crate::progress_pipe::ProgressPipe,
    ) -> impl FnMut(&ares_core::ValidationWarning) + 'a {
        move |warning| {
            pipe.collect_selected_advisory(&warning.message);
            self.record(&warning.message);
        }
    }

    #[cfg(not(target_os = "linux"))]
    pub(super) fn callback<'a>(&'a self) -> impl FnMut(&ares_core::ValidationWarning) + 'a {
        move |warning| self.record(&warning.message)
    }

    fn record(&self, warning: &str) {
        self.0.borrow_mut().push(warning.to_owned());
    }

    pub(super) fn flush(&self, diagnostics: &mut crate::diagnostics::DiagnosticLog) {
        for warning in self.0.borrow_mut().drain(..) {
            diagnostics.warning(format_args!("got warnings: {warning}"));
        }
    }
}

pub(super) fn base<'a>(args: &DirectSliceArgs) -> SlicerContext<'a> {
    let context = SlicerContext::new(0)
        .with_max_triangle_count(args.mtcpp.unwrap_or_default())
        .with_no_check(args.slice_no_check())
        .with_allow_mix_temp(args.allow_mix_temp)
        .with_slicedata_capture(args.slice_export_slicedata().is_some())
        .with_slicedata_load(crate::slice_cache::load_payload(
            args.slice_load_slicedata(),
        ))
        .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic)
        .with_orientation_diagnostic(&crate::orientation::print);
    if args.info {
        // The info text needs the oriented model and has printed the orientations.
        return context.with_orientation_diagnostic(&|_| {});
    }
    context
}

pub(super) fn slicedata_load_only(output: &Path, strict_mode: bool) -> Result<(), CliFailure> {
    #[cfg(target_os = "linux")]
    crate::result_json::write_action_result(output, (0, "Success."), (0, strict_mode), &[], &[]);
    #[cfg(not(target_os = "linux"))]
    let _ = (output, strict_mode);
    Ok(())
}
