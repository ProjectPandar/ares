use super::DiagnosticLog;

impl DiagnosticLog {
    pub(crate) fn debug_level(&self) -> i32 {
        self.debug
    }

    pub(crate) fn startup_version(&mut self) {
        if self.startup_version_logged {
            return;
        }
        self.startup_version_logged = true;
        // OrcaSlicer.cpp:1524–1538: a warning after CLI log setup, before input loading.
        self.warning(format_args!(
            "cli mode, Current OrcaSlicer Version {}",
            ares_core::ORCA_SLICER_COMPATIBILITY_VERSION
        ));
    }
}
