use super::DiagnosticLog;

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
