//! Plater holds the `Model::read_from_archive` result rather than reopening a project.

use super::{Model, PlaterSession, SessionInput};
use crate::{ThreeMfImport, ThreeMfImportDecision, ThreeMfImportInfo, project_slice::bed_center};

impl PlaterSession {
    /// The opened-published report (notices, pending Publish selection, title/recent policy).
    pub fn published_open(&self) -> Option<&crate::PublishedOpenReport> {
        self.published_open.as_ref()
    }

    /// Select the opened project's presets before publishing its live plater model.
    pub fn from_import_with_presets(
        mut imported: ThreeMfImport,
        filename: &str,
        catalog_json: &str,
        installed_filaments: &[String],
    ) -> Result<Self, crate::SliceError> {
        if imported.info.effective_strategy != ThreeMfImportDecision::Project {
            return Self::from_import(imported);
        }
        imported.model.make_instance_labels_unique();
        imported.model.ensure_window_on_bed(true);
        imported.model.initialize_import_plate();
        let published = imported
            .published
            .clone()
            .filter(|config| config.published && !config.config.is_empty());
        // Slice the original config with the actual request overrides and plater edits.
        let original = published
            .is_none()
            .then(|| Box::new(imported.model.copy_for_slice()));
        let mut opened = crate::profiles::select_imported_project_presets(
            &mut imported.model,
            filename,
            catalog_json,
            &imported.info.file_version,
        )?;
        let mut report = None;
        if let Some(published) = published {
            let catalog = crate::PresetCatalogHandle::from_json(catalog_json)?;
            let output = opened.apply_published(&catalog, &published, installed_filaments)?;
            imported
                .model
                .remap_published_filament_slots(&output.mixed_slot_relocations);
            opened.apply(&mut imported.model, &crate::ConfigOverrides::default())?;
            for key in [
                "orca_published",
                "orca_published_keys",
                "orca_published_material_keys",
                "orca_published_config",
                "orca_published_extruder_layout",
            ] {
                imported.model.documents_mut().model_metadata.remove(key);
            }
            report = Some(crate::PublishedOpenReport {
                pending_published_keys: published.published_keys.clone(),
                pending_material_keys: published.material_keys.clone(),
                pending_legacy_process: published.print_layout.extruder_ids.is_empty(),
                skipped_keys: output.skipped_keys,
                material_replacements: output.material_replacements,
                mixed_slot_relocations: output.mixed_slot_relocations,
            });
        }
        let original = original.unwrap_or_else(|| Box::new(imported.model.copy_for_slice()));
        let mut session = Self::hold_import(imported, SessionInput::Model(original));
        session.source_filename = filename.to_owned();
        session.opened_selection = Some(opened);
        session.published_open = report;
        let volume_types = session
            .project
            .settings()
            .project
            .gcode
            .nozzle_volume_type
            .0
            .clone();
        let has_stats = session
            .project
            .documents()
            .project_settings_raw
            .get("extruder_nozzle_stats")
            .is_some_and(|value| value.len() > 0);
        if !has_stats {
            session.seed_nozzle_stats(None, &volume_types);
        }
        session.reload_wipe_tower_positions()?;
        Ok(session)
    }

    pub fn from_import(mut imported: ThreeMfImport) -> Result<Self, crate::SliceError> {
        imported.model.make_instance_labels_unique();
        if imported.info.effective_strategy == ThreeMfImportDecision::Geometry {
            // Plater.cpp:9998–9999, 10011–10015: ground and center single-file
            // geometry on the current bed after the config-load decision.
            let project = &mut imported.model;
            let center = bed_center(&project.settings().printer.remaining.printable_area);
            project.ensure_window_on_bed(false);
            project.center_instances_around_point(center);
        }
        imported.model.initialize_import_plate();
        let mut session = Self::hold_import(imported, SessionInput::Bytes(Vec::new()));
        session.reload_wipe_tower_positions()?;
        Ok(session)
    }

    fn hold_import(mut imported: ThreeMfImport, input: SessionInput) -> Self {
        let auxiliary = std::mem::take(&mut imported.auxiliary);
        let mut session = Self::from_source(input, imported.model).with_auxiliary(auxiliary);
        session.import_info = Some(imported.info);
        session.apply_on_project_load();
        // `PartPlateList::load_from_3mf_structure` -> `reload_all_objects` (`PartPlate.cpp:7490-7537,8690`).
        session
            .plates
            .reload_all_objects(&Model(&mut session.project));
        session
    }

    pub fn current_profiles(
        &self,
        overrides: &crate::ConfigOverrides,
    ) -> Result<crate::ParsedPresetBundle, crate::SliceError> {
        let (project, _) = self.project.prepare_import_slice(overrides)?;
        crate::profiles::project_profile_bundle(&project)
    }

    pub fn import_info(&self) -> Option<&ThreeMfImportInfo> {
        self.import_info.as_ref()
    }

    pub(super) fn edited_plate_identity(
        &self,
        instance: &crate::ProjectInstance,
    ) -> Option<[u32; 3]> {
        // PartPlateList::reload_all_objects adds live instances without saved identify IDs
        // (PartPlate.cpp:7490–7515). Preserve the saved label when there is one;
        // imported models and the CLI arrange session (`arrange_cli_all`,
        // `OrcaSlicer.cpp:5619`) instead carry their allocated labels.
        let label = instance.saved_identify_id().or_else(|| {
            (self.import_info.is_some() || self.cli_arrange).then(|| instance.labeled_id())
        })?;
        Some([instance.object_id(), instance.instance_id(), label])
    }

    pub(in crate::plater) fn imported_model(
        &self,
    ) -> Option<(&crate::Project, crate::ThreeMfImportDecision)> {
        let info = self.import_info.as_ref()?;
        let model = match &self.input {
            SessionInput::Model(original) => original.as_ref(),
            SessionInput::Bytes(_) => &self.project,
        };
        Some((model, info.effective_strategy))
    }
}
