use std::path::Path;

use ares_core::SlicerContext;

use crate::{args::DirectSliceArgs, failure::CliFailure};

pub(super) struct ValidationWarnings {
    warnings: std::cell::RefCell<Vec<String>>,
    slicedata_fallbacks: std::cell::RefCell<Vec<ares_core::SliceDataFallback>>,
}

impl ValidationWarnings {
    pub(super) fn new() -> Self {
        Self {
            warnings: Default::default(),
            slicedata_fallbacks: Default::default(),
        }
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

    pub(super) fn slicedata_fallback(&self) -> impl Fn(ares_core::SliceDataFallback) + '_ {
        move |event| self.slicedata_fallbacks.borrow_mut().push(event)
    }

    fn record(&self, warning: &str) {
        self.warnings.borrow_mut().push(warning.to_owned());
    }

    pub(super) fn flush(&self, diagnostics: &mut crate::diagnostics::DiagnosticLog) {
        for warning in self.warnings.borrow_mut().drain(..) {
            diagnostics.warning(format_args!("got warnings: {warning}"));
        }
        for event in self.slicedata_fallbacks.borrow_mut().drain(..) {
            diagnostics.slicedata_load_fallback(event);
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
        .with_cli_path_conflict_check()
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
