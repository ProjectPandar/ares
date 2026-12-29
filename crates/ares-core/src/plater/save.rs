use super::{NO_EDITS, PlaterSession};
use crate::project::Project;
use crate::project::export::write_plater_project;
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};
use crate::{ConfigOverrides, Placement, ProfileRequest, ProfileSliceRequest, SliceError};

impl PlaterSession {
    /// Saves the edited model and its project presets without slicing any plate.
    pub fn save_project(&self, overrides: &ConfigOverrides) -> Result<Vec<u8>, SliceError> {
        self.with_session_project(overrides, |project| {
            self.save_with_config(project, project.documents().project_settings_raw.clone())
        })
    }

    /// Saves the edited model with the same preset composition as a plater slice.
    pub fn save_project_with_profiles<'a>(
        &self,
        request: impl ProfileRequest<'a>,
    ) -> Result<Vec<u8>, SliceError> {
        self.with_profile_project(request, |project| {
            self.save_with_config(project, project.documents().project_settings_raw.clone())
        })
    }

    fn save_with_config(
        &self,
        project: &Project,
        mut raw: ProjectSettingsRaw,
    ) -> Result<Vec<u8>, SliceError> {
        let count = match raw.get("filament_colour") {
            Some(RawConfigValue::List(values)) => values.len(),
            _ => self
                .project()
                .settings()
                .filament
                .gcode
                .filament_colour
                .0
                .len(),
        };
        crate::options::clamp_raw_filament_selectors(&mut raw, count);
        let edits = self.edits_with_reloaded_towers()?;
        if let Some((x, y)) = &edits.wipe_tower {
            for (key, list) in [("wipe_tower_x", x), ("wipe_tower_y", y)] {
                let values = list
                    .iter()
                    .map(|&value| crate::options::format_number(value))
                    .collect::<Vec<_>>();
                raw.insert_strings(key, &values);
            }
        }
        write_plater_project(project, &raw, Some(&self.plates()))
    }
}

impl PlaterSession {
    /// Runs `work` on the session's project under `overrides`, with the slot edits.
    pub(super) fn with_session_project<T>(
        &self,
        overrides: &ConfigOverrides,
        work: impl FnOnce(&Project) -> Result<T, SliceError>,
    ) -> Result<T, SliceError> {
        let (mut project, _) =
            self.source()
                .load(overrides, None, None, (false, false, None, ""))?;
        project.apply_purge_mode(self.purge_mode);
        project.apply_nozzle_stats(
            self.nozzle_stats
                .as_ref()
                .map(super::nozzle_stats::NozzleStats::wire),
        );
        project.replay_slot_options(&self.slot_changes)?;
        work(&project)
    }

    /// Runs `work` on the project composed from the selected presets, with the slot edits replayed
    /// on every route, as a plater slice composes it (`project_slice/profile_entry.rs`).
    pub(super) fn with_profile_project<'a, T>(
        &self,
        request: impl ProfileRequest<'a>,
        work: impl FnOnce(&Project) -> Result<T, SliceError>,
    ) -> Result<T, SliceError> {
        let composition = request.composition();
        let catalog_json = request.request().catalog_json.to_owned();
        let request = ProfileSliceRequest {
            plate: None,
            placement: Placement::None,
            ..request.request()
        };
        crate::profiles::with_edited_profile_source(
            self.source(),
            (request, composition),
            &NO_EDITS,
            |source| {
                let mut project = crate::project_slice::load_profile_project(&source)?;
                let embedded = crate::profiles::project_embedded_presets(&catalog_json)?;
                if !embedded.is_empty() {
                    let existing = &mut project.documents_mut().project_presets;
                    for preset in embedded {
                        existing.retain(|entry| {
                            !(entry.kind == preset.kind && entry.name == preset.name)
                        });
                        existing.push(preset);
                    }
                }
                project.apply_purge_mode(self.purge_mode);
                project.apply_nozzle_stats(
                    self.nozzle_stats
                        .as_ref()
                        .map(super::nozzle_stats::NozzleStats::wire),
                );
                project.replay_slot_options(&self.slot_changes)?;
                work(&project)
            },
        )
    }
}
