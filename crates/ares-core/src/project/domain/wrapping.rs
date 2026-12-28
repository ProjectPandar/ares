use super::Project;

impl Project {
    pub(crate) fn clear_cli_bbl_3mf(&mut self) {
        self.documents.cli_bbl_3mf = false;
        // OrcaSlicer.cpp:4414: the plates keep the size of the file under a loaded printer.
        if self.documents.bbl_family_3mf
            && let Some(bed) = self.cli_saved_bed.take()
        {
            self.merged_saved_plate_size = bed.plate_size();
        }
        if std::mem::take(&mut self.wrapping_removed) {
            self.set_wrapping_detection(true);
        }
    }

    fn set_wrapping_detection(&mut self, value: bool) {
        self.settings.process.gcode.enable_wrapping_detection.0 = value;
        self.documents.project_settings_raw.insert(
            "enable_wrapping_detection".to_owned(),
            crate::project::raw_settings::RawConfigValue::Text(u8::from(value).to_string()),
        );
    }

    /// `OrcaSlicer.cpp:1547,1792,4287-4290`: a BBL-family 3MF older than 2.2.0
    /// force-disables wrapping detection after presets and CLI overrides; a
    /// missing or unreadable version stays at the default 0.0.0.
    pub(crate) fn bbl_removes_wrapping(&self) -> bool {
        if !self.documents.cli_bbl_3mf {
            return false;
        }
        match self.documents.preset_file_version.as_deref() {
            Some(version) => crate::project::preset_version::older_than(version, (2, 2, 0)),
            None => true,
        }
    }

    pub(crate) fn apply_legacy_bbl_wrapping_disable(&mut self) {
        if !self.bbl_removes_wrapping() {
            return;
        }
        self.wrapping_removed |= self.settings.process.gcode.enable_wrapping_detection.0;
        self.set_wrapping_detection(false);
    }
}
