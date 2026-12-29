use std::fmt;

use super::DiagnosticLog;

#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd, Default)]
pub(super) enum LoadingReports {
    #[default]
    Nothing,
    PresetFiles,
    Loading,
}

impl DiagnosticLog {
    pub(crate) fn bed_default_warning(
        &mut self,
        overrides: &ares_core::ConfigOverrides,
        applies: bool,
        machine_named: bool,
    ) {
        if !applies || !machine_named {
            return;
        }
        if let Some(error) = overrides.preset_bundle_error() {
            self.warning(format_args!(
                "CLI: no preset bundle for curr_bed_type default: {error}"
            ));
        }
    }

    pub(crate) fn preset_files_reported(&self) -> bool {
        self.loading_reports >= LoadingReports::PresetFiles
    }

    pub(crate) fn set_preset_files_reported(&mut self) {
        self.loading_reports = self.loading_reports.max(LoadingReports::PresetFiles);
    }

    pub(crate) fn set_loading_reported(&mut self) {
        self.loading_reports = LoadingReports::Loading;
    }

    pub(super) fn loading_reported(&self) -> bool {
        self.loading_reports == LoadingReports::Loading
    }

    pub(super) fn loading_error(&mut self, message: fmt::Arguments<'_>) {
        if !self.loading_reported() {
            self.error(message);
        }
    }

    pub(super) fn preset_file_error(&mut self, message: fmt::Arguments<'_>) {
        if !self.preset_files_reported() {
            self.error(message);
        }
    }
}
