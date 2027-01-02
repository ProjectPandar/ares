use super::{PlaterEdits, PlaterSession};
use crate::PlatePictures;
use crate::project::Project;
use crate::project::export::{ProjectExportMode, ProjectExtras, write_plater_project};
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};
use crate::{ConfigOverrides, Placement, ProfileRequest, ProfileSliceRequest, SliceError};

/// The plates of a sliced-file export: 1-based id, stored slice and G-code.
type SlicedPlates<'a> = Vec<(u32, &'a crate::WindowSliceSnapshot, Vec<u8>)>;

impl PlaterSession {
    /// Saves the edited model and its project presets without slicing any plate.
    pub fn save_project(&self, overrides: &ConfigOverrides) -> Result<Vec<u8>, SliceError> {
        self.save_project_with_pictures(overrides, None)
    }

    /// Saves the edited project with the GUI-rendered plate pictures.
    pub fn save_project_with_pictures(
        &self,
        overrides: &ConfigOverrides,
        pictures: Option<&PlatePictures>,
    ) -> Result<Vec<u8>, SliceError> {
        self.with_session_project(overrides, |project| {
            self.save_with_config(
                project,
                project.documents().project_settings_raw.clone(),
                ProjectExportMode::Project,
                pictures,
            )
        })
    }

    /// File > `Export Generic 3MF...` (`Plater::export_core_3mf`): the
    /// project archive with one unsplit `3D/3dmodel.model`.
    pub fn export_generic_3mf(&self, overrides: &ConfigOverrides) -> Result<Vec<u8>, SliceError> {
        self.export_generic_3mf_with_pictures(overrides, None)
    }

    /// Generic 3MF export with the GUI-rendered plate pictures.
    pub fn export_generic_3mf_with_pictures(
        &self,
        overrides: &ConfigOverrides,
        pictures: Option<&PlatePictures>,
    ) -> Result<Vec<u8>, SliceError> {
        self.with_session_project(overrides, |project| {
            self.save_with_config(
                project,
                project.documents().project_settings_raw.clone(),
                ProjectExportMode::Generic,
                pictures,
            )
        })
    }

    /// Saves the edited model with the same preset composition as a plater slice.
    pub fn save_project_with_profiles<'a>(
        &self,
        request: impl ProfileRequest<'a>,
    ) -> Result<Vec<u8>, SliceError> {
        self.save_project_with_profiles_and_pictures(request, None)
    }

    /// Saves the composed project archive with the GUI-rendered plate pictures.
    pub fn save_project_with_profiles_and_pictures<'a>(
        &self,
        request: impl ProfileRequest<'a>,
        pictures: Option<&PlatePictures>,
    ) -> Result<Vec<u8>, SliceError> {
        self.with_profile_project(request, |project| {
            self.save_with_config(
                project,
                project.documents().project_settings_raw.clone(),
                ProjectExportMode::Project,
                pictures,
            )
        })
    }

    /// File > `Export Generic 3MF...` composed with the selected presets.
    pub fn export_generic_3mf_with_profiles<'a>(
        &self,
        request: impl ProfileRequest<'a>,
    ) -> Result<Vec<u8>, SliceError> {
        self.export_generic_3mf_with_profiles_and_pictures(request, None)
    }

    /// Generic 3MF export composed with the selected presets and rendered pictures.
    pub fn export_generic_3mf_with_profiles_and_pictures<'a>(
        &self,
        request: impl ProfileRequest<'a>,
        pictures: Option<&PlatePictures>,
    ) -> Result<Vec<u8>, SliceError> {
        self.with_profile_project(request, |project| {
            self.save_with_config(
                project,
                project.documents().project_settings_raw.clone(),
                ProjectExportMode::Generic,
                pictures,
            )
        })
    }

    /// Stores the package facts and G-code of one successful session plate
    /// slice for `File > Export plate sliced file...`.
    pub fn store_window_slice(&mut self, plate: u32, snapshot: crate::WindowSliceSnapshot) {
        self.window_slices.insert(plate, snapshot);
    }

    /// Window sliced-file export (`Plater::export_gcode_3mf`, `Plater.cpp:19666-19749`
    /// at v2.5.5): reuses the stored slice snapshots of `plates` (1-based ids)
    /// with the window `full_config_secure` settings, no re-slice.
    pub fn export_gcode_3mf(
        &self,
        overrides: &ConfigOverrides,
        plates: Vec<(u32, Vec<u8>)>,
    ) -> Result<Vec<u8>, SliceError> {
        self.export_gcode_3mf_with_pictures(overrides, plates, None)
    }

    /// Window sliced-file export with the GUI-rendered plate pictures.
    pub fn export_gcode_3mf_with_pictures(
        &self,
        overrides: &ConfigOverrides,
        plates: Vec<(u32, Vec<u8>)>,
        pictures: Option<&PlatePictures>,
    ) -> Result<Vec<u8>, SliceError> {
        let plates = self.sliced_plates(plates)?;
        self.with_session_project(overrides, |project| {
            self.write_sliced(project, plates, pictures)
        })
    }

    /// Window sliced-file export composed with the selected presets and rendered pictures.
    pub fn export_gcode_3mf_with_profiles_and_pictures<'a>(
        &self,
        request: impl ProfileRequest<'a>,
        plates: Vec<(u32, Vec<u8>)>,
        pictures: Option<&PlatePictures>,
    ) -> Result<Vec<u8>, SliceError> {
        let plates = self.sliced_plates(plates)?;
        self.with_profile_project(request, |project| {
            self.write_sliced(project, plates, pictures)
        })
    }

    fn sliced_plates(
        &self,
        mut gcodes: Vec<(u32, Vec<u8>)>,
    ) -> Result<SlicedPlates<'_>, SliceError> {
        gcodes.sort_by_key(|(id, _)| *id);
        let mut selected = SlicedPlates::new();
        for (id, gcode) in gcodes {
            if selected.iter().any(|(seen, _, _)| *seen == id) {
                continue;
            }
            if let Some(snapshot) = self.window_slices.get(&id) {
                selected.push((id, snapshot, gcode));
            }
        }
        if selected.is_empty() {
            return Err(SliceError::InvalidInput(
                "sliced export requires a ready sliced plate".into(),
            ));
        }
        Ok(selected)
    }

    fn write_sliced(
        &self,
        project: &Project,
        plates: SlicedPlates<'_>,
        pictures: Option<&PlatePictures>,
    ) -> Result<Vec<u8>, SliceError> {
        let raw = self.window_project_settings(project.documents().project_settings_raw.clone())?;
        let settings = crate::project::export::write_secure_project_settings(&raw)?;
        crate::project::export::export_window_sliced_3mf(
            self.project(),
            settings,
            plates,
            pictures,
            self.auxiliary(),
        )
    }

    fn window_project_settings(
        &self,
        mut raw: ProjectSettingsRaw,
    ) -> Result<ProjectSettingsRaw, SliceError> {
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
        Ok(raw)
    }

    /// Writes the session's own model with the settings and project presets of `project`, the
    /// copy composed from the presets (`Plater::export_3mf`, `Plater.cpp:20682-20690`).
    fn save_with_config(
        &self,
        project: &Project,
        raw: ProjectSettingsRaw,
        mode: ProjectExportMode,
        pictures: Option<&PlatePictures>,
    ) -> Result<Vec<u8>, SliceError> {
        let raw = self.window_project_settings(raw)?;
        write_plater_project(
            self.project(),
            &raw,
            Some(&self.plates()),
            ProjectExtras {
                mode,
                pictures,
                auxiliary: self.auxiliary(),
                presets: &project.documents().project_presets,
            },
        )
    }
}

impl PlaterSession {
    /// Runs `work` on the session's project under `overrides`, with the slot edits.
    pub(super) fn with_session_project<T>(
        &self,
        overrides: &ConfigOverrides,
        work: impl FnOnce(&Project) -> Result<T, SliceError>,
    ) -> Result<T, SliceError> {
        let (mut project, _) = self.source().load(
            overrides,
            None,
            None,
            (false, false, None, &self.source_filename),
        )?;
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
        let edits = PlaterEdits {
            slot_changes: self.slot_changes.clone(),
            ..PlaterEdits::default()
        };
        crate::profiles::with_edited_profile_source(
            self.source(),
            (request, composition),
            &edits,
            |source| {
                let refreshed = source.profile.is_none();
                let mut project = crate::project_slice::load_profile_project(&source)?;
                if refreshed {
                    project.replay_slot_options(&edits.slot_changes)?;
                }
                let embedded = crate::profiles::project_embedded_presets(&catalog_json)?;
                let existing = &mut project.documents_mut().project_presets;
                for preset in embedded {
                    existing
                        .retain(|entry| !(entry.kind == preset.kind && entry.name == preset.name));
                    existing.push(preset);
                }
                project.apply_purge_mode(self.purge_mode);
                project.apply_nozzle_stats(
                    self.nozzle_stats
                        .as_ref()
                        .map(super::nozzle_stats::NozzleStats::wire),
                );
                work(&project)
            },
        )
    }
}

impl PlaterSession {
    /// `Plater::export_published_3mf` (`Plater.cpp:19816-19986`): writes a
    /// `MinimalPublished` archive from the session's current full config.
    pub fn export_published_3mf(
        &self,
        overrides: &ConfigOverrides,
        published_keys: &[String],
        material_entries: &[crate::PublishedMaterialEntry],
        pictures: Option<&PlatePictures>,
    ) -> Result<crate::PublishedExport, SliceError> {
        self.with_session_project(overrides, |project| {
            self.export_published_project(project, published_keys, material_entries, pictures)
        })
    }

    /// Published export composed from the selected presets, as Save Project with profiles.
    pub fn export_published_3mf_with_profiles<'a>(
        &self,
        request: impl ProfileRequest<'a>,
        published_keys: &[String],
        material_entries: &[crate::PublishedMaterialEntry],
        pictures: Option<&PlatePictures>,
    ) -> Result<crate::PublishedExport, SliceError> {
        self.with_profile_project(request, |project| {
            self.export_published_project(project, published_keys, material_entries, pictures)
        })
    }

    fn export_published_project(
        &self,
        project: &Project,
        published_keys: &[String],
        material_entries: &[crate::PublishedMaterialEntry],
        pictures: Option<&PlatePictures>,
    ) -> Result<crate::PublishedExport, SliceError> {
        let raw = self.window_project_settings(project.documents().project_settings_raw.clone())?;
        crate::project::export::export_published_3mf(
            crate::project::export::PublishedExportRequest {
                project,
                raw: &raw,
                published_keys,
                material_entries,
                auxiliary: self.auxiliary(),
                pictures,
            },
        )
    }
}
