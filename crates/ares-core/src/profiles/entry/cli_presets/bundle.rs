use super::CliPresetProject;
use crate::ConfigOverrides;

impl CliPresetProject {
    /// `PartPlate.cpp:8732` / `MultiNozzleUtils.cpp:900-916`: each plate without
    /// `<nozzle>` tags and without a single nozzle group per filament takes the fallback.
    pub fn legacy_nozzle_info_warning_count(&self) -> usize {
        let Some(loaded) = self.loaded.as_deref() else {
            return 0;
        };
        if !loaded.is_bbl_family_3mf() {
            return 0;
        }
        let project = loaded.project();
        (0..project.plates().len().max(1))
            .filter(|index| {
                project
                    .slice_info_plate(*index)
                    .is_none_or(|plate| plate.requires_fallback())
            })
            .count()
    }

    /// `OrcaSlicer.cpp:4069-4083`: the flush palette warning selected by the
    /// project palette, matrix presence and nozzle/colour changes.
    pub fn flush_colors_warning(&self, overrides: &ConfigOverrides) -> Option<&'static str> {
        let loaded = self.loaded.as_deref()?;
        let project = loaded.project();
        let raw = &project.documents().project_settings_raw;
        let mut context = crate::options::flush_matrix::PreparationContext::capture(
            raw,
            overrides,
            loaded.is_bbl_family_3mf(),
        )
        .ok()?;
        context.bind_filament_count(project.cli_filament_count());
        crate::options::flush_matrix::palette_warning(project.settings(), raw, &context)
            .ok()
            .flatten()
    }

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
