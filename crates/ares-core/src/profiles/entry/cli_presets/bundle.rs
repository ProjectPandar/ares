use super::CliPresetProject;
use crate::ConfigOverrides;

impl CliPresetProject {
    /// `OrcaSlicer.cpp:3375`: the CLI defaults `curr_bed_type` unless the command
    /// line sets it or a Bambu-family project (`:1865`) names its printer.
    pub fn bed_default_applies(&self, overrides: &ConfigOverrides) -> bool {
        !overrides.has_override("curr_bed_type")
            && self
                .loaded
                .as_deref()
                .filter(|loaded| loaded.is_bbl_family_3mf())
                .and_then(|loaded| loaded.embedded_raw())
                .and_then(|raw| raw.get("printer_settings_id"))
                .and_then(|value| value.token())
                .is_none_or(|name| name.is_empty())
    }
}
