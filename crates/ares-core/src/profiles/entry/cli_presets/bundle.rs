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
        let plates = project.plates();
        let infos = &project.documents().slice_plates;
        let indexed = infos.iter().any(|plate| plate.index.is_some());
        (0..plates.len().max(1))
            .filter(|index| {
                let id = plates
                    .get(*index)
                    .map(|plate| plate.id() as i32)
                    .unwrap_or(*index as i32 + 1);
                let info = infos
                    .iter()
                    .find(|plate| plate.index == Some(id))
                    .or_else(|| (!indexed).then(|| infos.get(*index)).flatten());
                info.is_none_or(|plate| plate.requires_fallback())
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

    /// `OrcaSlicer.cpp:3374`: the CLI defaults `curr_bed_type` only when the
    /// loaded project has neither a printer nor a bed type of its own.
    pub fn bed_default_applies(&self, overrides: &ConfigOverrides) -> bool {
        if overrides.has_override("curr_bed_type") {
            return false;
        }
        let raw = self
            .loaded
            .as_deref()
            .and_then(|loaded| loaded.embedded_raw());
        let printer_empty = raw
            .and_then(|raw| raw.get("printer_settings_id"))
            .and_then(|value| value.token())
            .is_none_or(|name| name.is_empty());
        let no_bed = raw.is_none_or(|raw| !raw.contains_key("curr_bed_type"));
        printer_empty && no_bed
    }
}
