//! Slice-local Model/config state for `Print::apply`, retaining shared mesh storage.

use super::Project;
use crate::{ConfigOverrides, SliceError, options::flush_matrix::PreparationContext};

impl Project {
    // PartPlateList initializes the first plate before Plater loads model objects (PartPlate.cpp:5990–5993).
    pub(crate) fn initialize_import_plate(&mut self) {
        if !self.plates.is_empty() {
            return;
        }
        let instances = self
            .objects
            .iter()
            .flat_map(|object| {
                object.instances.iter().map(|instance| {
                    [
                        object.id,
                        instance.instance_id,
                        instance.loaded_label_id().unwrap_or(0),
                    ]
                })
            })
            .collect();
        self.plates.push(super::PlateMetadata::new(1, instances));
        self.documents
            .model_settings
            .plates
            .push(crate::project::model_settings::PlateSettings {
                metadata: Vec::new(),
                model_instances: Vec::new(),
            });
    }

    pub(crate) fn copy_for_slice(&self) -> Self {
        Self {
            models: self.models.clone(),
            objects: self.objects.clone(),
            plates: self.plates.clone(),
            settings: self.settings.clone(),
            documents: self.documents.clone_shallow(),
            import_scope: self.import_scope,
            plate_view: self.plate_view,
            cli_plate_placement: self.cli_plate_placement,
            has_plate_records: self.has_plate_records,
            cli_clearance_changed: self.cli_clearance_changed,
            cli_sliced_count: self.cli_sliced_count,
            cli_repetitions_arranged: self.cli_repetitions_arranged,
            cli_arrange_retry_ids: self.cli_arrange_retry_ids,
            cli_arranged_plate_reloads: self.cli_arranged_plate_reloads,
            pending_bed_reduction: self.pending_bed_reduction,
            saved_load: self.saved_load.clone(),
            cli_saved_bed: self.cli_saved_bed.clone(),
            cli_enable_timelapse: self.cli_enable_timelapse,
            embedded_config_nonempty: self.embedded_config_nonempty,
            wrapping_removed: self.wrapping_removed,
            merged_saved_first: self.merged_saved_first,
            merged_saved_plate_size: self.merged_saved_plate_size,
            cli_loaded_object_id: self.cli_loaded_object_id,
            cli_saved_plate_count: self.cli_saved_plate_count,
            cli_plate_records_cleared: self.cli_plate_records_cleared,
            cli_orient_marks: self.cli_orient_marks.clone(),
            cli_repair_id_offset: self.cli_repair_id_offset,
            cli_assembled_plate_entries: self.cli_assembled_plate_entries.clone(),
            cli_assembled_plate_contained: self.cli_assembled_plate_contained.clone(),
            import_skipped_ids: self.import_skipped_ids.clone(),
            plate_origin: self.plate_origin,
            plates_custom_gcodes: self.plates_custom_gcodes.clone(),
            curr_plate_index: self.curr_plate_index,
            partplate_curr_index: self.partplate_curr_index,
            next_object_id: self.next_object_id,
            next_volume_id: self.next_volume_id,
            cli_used_filaments: self.cli_used_filaments.clone(),
            cli_filament_count: self.cli_filament_count,
            cli_plate_replaced: self.cli_plate_replaced.clone(),
            cli_report_settings: self.cli_report_settings,
            loader_errors: self.loader_errors.clone(),
        }
    }

    pub(crate) fn prepare_import_slice(
        &self,
        overrides: &ConfigOverrides,
    ) -> Result<(Self, PreparationContext), SliceError> {
        let preparation = PreparationContext::capture(
            &self.documents.project_settings_raw,
            overrides,
            self.documents.bbl_family_3mf,
        )?;
        let mut project = self.copy_for_slice();
        if !overrides.is_empty() {
            let raw = &mut project.documents.project_settings_raw;
            overrides.apply(raw)?;
            raw.handle_legacy_after_overrides(overrides);
            raw.normalize_wire_vector_shapes()
                .map_err(SliceError::InvalidInput)?;
            raw.normalize_scalar_arrays()
                .map_err(SliceError::InvalidInput)?;
            project.settings =
                crate::options::json_deserialize::with_overrides::
                    deserialize_preset_project_builder_with_overrides(
                    raw.clone().into_object(),
                    overrides,
                )
                .map_err(|error| {
                    SliceError::InvalidInput(format!(
                        "imported project settings are invalid: {error}"
                    ))
                })?
                .resolve();
        }
        Ok((project, preparation))
    }
}
