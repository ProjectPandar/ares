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

    /// The plater's edited printer `extruder_nozzle_stats`, which full_fff_config takes from the edited
    /// printer config.
    pub(crate) fn apply_nozzle_stats(&mut self, stats: Option<Vec<String>>) {
        let Some(stats) = stats else { return };
        self.documents
            .project_settings_raw
            .insert_strings("extruder_nozzle_stats", &stats);
    }
}
