use super::Project;

#[derive(Clone, Debug, Default)]
pub(crate) struct SavedLoadState {
    pub(crate) pending: Vec<crate::SavedProjectDiagnostic>,
    pub(crate) preset: Vec<crate::SavedProjectDiagnostic>,
    pub(crate) palette: Option<Vec<crate::SavedProjectDiagnostic>>,
    pub(crate) mapping: Vec<crate::SavedProjectDiagnostic>,
    pub(crate) skip: Vec<crate::SavedProjectDiagnostic>,
    pub(crate) explicit_filaments: bool,
    wipe_tower_captured: bool,
    wipe_tower_original: Option<(usize, usize)>,
}

impl Project {
    pub(crate) fn set_saved_load_events(
        &mut self,
        palette: Vec<crate::SavedProjectDiagnostic>,
        mapping: Vec<crate::SavedProjectDiagnostic>,
    ) {
        self.saved_load.palette = Some(palette);
        self.saved_load.mapping = mapping;
    }

    pub(crate) fn record_saved_load_events(
        &mut self,
        preparation: &crate::options::flush_matrix::PreparationContext,
        overrides: &crate::ConfigOverrides,
        mapping_outcome: crate::project::MappingOutcome,
        (explicit_filaments, preset_warning): (bool, Option<crate::SavedProjectDiagnostic>),
    ) -> Result<(), crate::SliceError> {
        let palette = crate::options::flush_matrix::saved_project_palette_events(
            self.settings(),
            &self.documents().project_settings_raw,
            preparation,
            overrides,
            mapping_outcome,
        )?;
        let mapping = crate::options::flush_matrix::saved_project_mapping_events(mapping_outcome);
        self.set_saved_load_events(palette, mapping);
        self.set_saved_explicit_filaments(explicit_filaments);
        if let Some(event) = preset_warning {
            self.push_saved_load_preset(event);
        }
        Ok(())
    }

    pub(crate) fn set_saved_load_skip(&mut self, skip: Vec<crate::SavedProjectDiagnostic>) {
        self.saved_load.skip = skip;
    }

    pub(crate) fn set_saved_explicit_filaments(&mut self, enabled: bool) {
        self.saved_load.explicit_filaments = enabled;
    }

    pub(crate) fn push_saved_load_preset(&mut self, event: crate::SavedProjectDiagnostic) {
        self.saved_load.preset.push(event);
    }

    pub(crate) fn capture_wipe_tower_lengths(&mut self) {
        if self.saved_load.wipe_tower_captured {
            return;
        }
        let raw = &self.documents.project_settings_raw;
        self.saved_load.wipe_tower_original =
            (raw.get("wipe_tower_x").is_some() && raw.get("wipe_tower_y").is_some()).then(|| {
                (
                    raw.decoded_vector_len("wipe_tower_x"),
                    raw.decoded_vector_len("wipe_tower_y"),
                )
            });
        self.saved_load.wipe_tower_captured = true;
    }

    /// Palette load events for a project composed by a CLI loader
    /// (`OrcaSlicer.cpp:3874-3891,4026-4031`).
    pub fn cli_palette_diagnostics(
        &self,
        overrides: &crate::ConfigOverrides,
    ) -> Result<Vec<crate::SavedProjectDiagnostic>, crate::SliceError> {
        let preparation = crate::options::flush_matrix::PreparationContext::capture(
            &self.documents().project_settings_raw,
            overrides,
            self.documents().bbl_family_3mf,
        )?;
        crate::options::flush_matrix::saved_project_palette_events(
            &self.settings,
            &self.documents().project_settings_raw,
            &preparation,
            overrides,
            crate::project::MappingOutcome::default(),
        )
    }

    /// Palette load events for CLI export routes that compose settings without
    /// loading geometry (`OrcaSlicer.cpp:3850-4032`).
    pub fn cli_palette_diagnostics_for_settings(
        settings: &[crate::LoadSettingsFile<'_>],
        filaments: &[crate::LoadSettingsFile<'_>],
        loaded_sources: Option<&crate::LoadedPresetSources>,
        overrides: &crate::ConfigOverrides,
    ) -> Result<Vec<crate::SavedProjectDiagnostic>, crate::SliceError> {
        let (settings_value, raw, _) =
            crate::project_slice::option_stl::default_settings_with_overrides(
                &crate::SliceOptions::default(),
                overrides,
            )?;
        let model = Project::from_cli_models(Vec::new()).with_settings_raw(settings_value, raw);
        let project = if settings.is_empty() && filaments.is_empty() {
            model
        } else {
            let request = crate::LoadSettingsSliceRequest {
                filename: "",
                catalog_json: None,
                loaded_sources,
                uptodate: false,
                settings,
                filaments,
                plate: None,
                overrides,
                placement: crate::profiles::Placement::None,
                orient: false,
                sliced_plate: &mut Default::default(),
            };
            crate::profiles::entry::load_settings::compose_project_for_model(&model, request, Ok)?
        };
        project.cli_palette_diagnostics(overrides)
    }

    /// Ordered saved-project load events for the CLI diagnostic sink:
    /// palette, skip-modified, mapping, bed reduction, nozzle per plate, then
    /// plate wipe-tower position reuse.
    pub fn saved_project_load_events(&self) -> Vec<crate::SavedProjectDiagnostic> {
        self.assemble_saved_load_events(
            self.saved_load.palette.clone().unwrap_or_default(),
            self.saved_load.mapping.clone(),
        )
    }

    /// Load events followed by diagnostics queued after load (arrange, tower fitting).
    pub fn take_saved_project_load_events(&mut self) -> Vec<crate::SavedProjectDiagnostic> {
        let mut events = self.saved_project_load_events();
        events.append(&mut self.saved_load.pending);
        events
    }

    pub(crate) fn saved_project_load_events_for(
        &self,
        preparation: &crate::options::flush_matrix::PreparationContext,
        overrides: &crate::ConfigOverrides,
    ) -> Vec<crate::SavedProjectDiagnostic> {
        let palette = self.saved_load.palette.clone().unwrap_or_else(|| {
            crate::options::flush_matrix::saved_project_palette_events(
                &self.settings,
                &self.documents.project_settings_raw,
                preparation,
                overrides,
                crate::project::MappingOutcome::default(),
            )
            .unwrap_or_default()
        });
        self.assemble_saved_load_events(palette, self.saved_load.mapping.clone())
    }

    fn assemble_saved_load_events(
        &self,
        palette: Vec<crate::SavedProjectDiagnostic>,
        mapping: Vec<crate::SavedProjectDiagnostic>,
    ) -> Vec<crate::SavedProjectDiagnostic> {
        let mut events = self.saved_load.preset.clone();
        events.extend(palette);
        events.extend(self.saved_load.skip.iter().cloned());
        events.extend(mapping);
        if let Some((old, new)) = self.pending_bed_reduction {
            events.push(crate::SavedProjectDiagnostic::BedReduction { old, new });
        }
        let plate_count = self.plates.len().max(self.cli_saved_plate_count as usize);
        let fallback_plates = (0..plate_count)
            .filter(|&plate| {
                self.slice_info_plate(plate)
                    .is_none_or(crate::project::domain::SliceInfoPlate::requires_fallback)
            })
            .count();
        events.extend(std::iter::repeat_n(
            crate::SavedProjectDiagnostic::NozzleInfoFallback,
            fallback_plates,
        ));
        let filament_count = self
            .documents
            .project_settings_raw
            .decoded_vector_len("filament_colour");
        let smooth_timelapse = self
            .documents
            .project_settings_raw
            .get("timelapse_type")
            .is_some_and(|value| value.token().is_some_and(|token| token == "1"));
        if (filament_count > 1 || smooth_timelapse)
            && let Some((x, y)) = self.effective_wipe_tower_lengths()
        {
            push_wipe_tower_reuse(&mut events, plate_count, x, y);
        }
        events
    }

    fn effective_wipe_tower_lengths(&self) -> Option<(usize, usize)> {
        if self.saved_load.wipe_tower_captured {
            return self.saved_load.wipe_tower_original;
        }
        let raw = &self.documents.project_settings_raw;
        (raw.get("wipe_tower_x").is_some() && raw.get("wipe_tower_y").is_some()).then(|| {
            (
                raw.decoded_vector_len("wipe_tower_x"),
                raw.decoded_vector_len("wipe_tower_y"),
            )
        })
    }

    pub(crate) fn ensure_saved_load_prefix(
        &mut self,
        preparation: &crate::options::flush_matrix::PreparationContext,
        overrides: &crate::ConfigOverrides,
    ) {
        if self.saved_load.palette.is_some() {
            return;
        }
        if let Ok(events) = crate::options::flush_matrix::saved_project_palette_events(
            &self.settings,
            &self.documents.project_settings_raw,
            preparation,
            overrides,
            crate::project::MappingOutcome::default(),
        ) {
            self.saved_load.palette = Some(events);
        }
    }

    pub(crate) fn push_saved_project_diagnostic(&mut self, event: crate::SavedProjectDiagnostic) {
        self.saved_load.pending.push(event);
    }

    pub(crate) fn take_saved_project_diagnostics(&mut self) -> Vec<crate::SavedProjectDiagnostic> {
        std::mem::take(&mut self.saved_load.pending)
    }
}

fn push_wipe_tower_reuse(
    events: &mut Vec<crate::SavedProjectDiagnostic>,
    plate_count: usize,
    x: usize,
    y: usize,
) {
    for plate_index in 0..plate_count {
        if plate_index >= x || plate_index >= y {
            events.push(crate::SavedProjectDiagnostic::WipeTowerPositionReuse {
                plate: plate_index + 1,
                x,
                y,
            });
        }
    }
}
