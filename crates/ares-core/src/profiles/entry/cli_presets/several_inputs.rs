use super::{CliPresetProject, SettingsArrange};

impl CliPresetProject {
    /// A later positional input was read, and it cannot be a BBL-family 3MF (`:1762-1766`):
    /// the run's `is_bbl_3mf` is now false (`OrcaSlicer.cpp:1740`).
    pub fn followed_by_input(&mut self) {
        if let Some(loaded) = self.loaded.as_deref_mut() {
            loaded.project_mut().clear_cli_bbl_3mf();
        }
    }

    /// Whether the run's last positional input is this BBL-family 3MF.
    pub fn is_cli_bbl_3mf(&self) -> bool {
        self.project()
            .is_some_and(|project| project.documents().cli_bbl_3mf)
    }

    /// Arranges the plates before the settings are exported.
    pub fn arrange_for_settings(&mut self, arrange: SettingsArrange) {
        self.arrange = Some(arrange);
    }
}
