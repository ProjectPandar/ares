use super::Project;
use crate::ProjectPrimeVolumeMode;
use crate::project::raw_settings::RawConfigValue;

impl Project {
    pub(crate) fn apply_purge_mode(&mut self, mode: Option<ProjectPrimeVolumeMode>) {
        let Some(mode) = mode else { return };
        self.settings.project.print.prime_volume_mode = mode;
        self.documents.project_settings_raw.insert(
            "prime_volume_mode".to_owned(),
            RawConfigValue::Text(mode.as_str().to_owned()),
        );
    }
}
