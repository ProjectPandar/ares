//! Retained refresh-file diagnostics (`OrcaSlicer.cpp:2559-2615,2697-2730`).

use super::DiagnosticLog;

impl DiagnosticLog {
    pub(crate) fn refresh_wrong_name(&mut self, kind: &str, file: &str, current: &str) {
        self.loading_error(format_args!(
            "wrong {kind} config file {file} loaded, current {kind} config name {current} "
        ));
    }

    pub(crate) fn refresh_wrong_filament_name(&mut self, file: &str, current: &str, index: usize) {
        self.loading_error(format_args!(
            "wrong filament config file {file} loaded, current filament config name {current}, index {index}"
        ));
    }

    pub(crate) fn refresh_invalid_settings_type(&mut self, kind: &str, file: &str) {
        self.loading_error(format_args!(
            "found invalid config type {kind} from config {file} "
        ));
    }

    pub(crate) fn refresh_unknown_filament_type(&mut self, kind: &str, file: &str) {
        self.loading_error(format_args!(
            "run: unknown config type {kind} of file {file} in load-filaments"
        ));
    }

    pub(crate) fn refresh_filament_failure(&mut self, file: &str, index: usize) {
        self.loading_error(format_args!(
            "load uptodate_filaments {file} fail, index {index}!"
        ));
    }

    pub(crate) fn refresh_filament_count(&mut self, actual: usize, expected: usize) {
        self.loading_error(format_args!(
            "uptodate_filaments size {actual} not equal to filament_count {expected} "
        ));
    }

    pub(crate) fn bed_reduction(&mut self, [x, y, z]: [i32; 3], [w, d, h]: [i32; 3]) {
        // OrcaSlicer.cpp:4420–4424 logs the reduction once and continues loading.
        if self.bed_reduction_logged || self.loading_reported() {
            return;
        }
        self.bed_reduction_logged = true;
        self.error(format_args!(
            "old printable size {{{x}, {y}, {z}}} is larger than new printable size {{{w}, {d}, {h}}}, the object size should be limited"
        ));
    }
}
