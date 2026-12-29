use super::CliPresetProject;
use crate::ConfigOverrides;

impl CliPresetProject {
    /// `PartPlate::reload_all_objects` / `load_nozzle_infos_with_compatibility`
    /// (`MultiNozzleUtils.cpp:900-916`): older 3MF plates without `<nozzle>`
    /// tags and without a single nozzle group per filament take the fallback.
    pub fn legacy_nozzle_info_warning(&self) -> bool {
        use std::io::Read;
        if !self.is_bbl_family_3mf() {
            return false;
        }
        let Ok(mut archive) = zip::ZipArchive::new(std::io::Cursor::new(self.input.as_slice()))
        else {
            return false;
        };
        let Ok(mut file) = archive.by_name("Metadata/slice_info.config") else {
            return false;
        };
        let mut bytes = Vec::new();
        if file.read_to_end(&mut bytes).is_err() {
            return false;
        }
        let text = String::from_utf8_lossy(&bytes);
        if text.contains("<nozzle ") {
            return false;
        }
        let mut count = 0usize;
        let mut valid = true;
        for tag in text.split("<filament ").skip(1) {
            count += 1;
            let tag = tag.split('>').next().unwrap_or_default();
            let Some(start) = tag.find("group_id=\"") else {
                valid = false;
                break;
            };
            let rest = &tag[start + 10..];
            let value = &rest[..rest.find('"').unwrap_or(0)];
            if value
                .split(',')
                .filter(|token| !token.trim().is_empty())
                .count()
                != 1
            {
                valid = false;
                break;
            }
        }
        count == 0 || !valid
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
