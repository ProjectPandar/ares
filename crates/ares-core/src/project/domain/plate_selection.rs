use std::collections::BTreeMap;

mod metadata;

use super::{ImportScope, Project};
use crate::options::json_deserialize::with_overrides::deserialize_config_values_ref_with_overrides;
pub(crate) use crate::project::plate_bounds::{
    compute_colum_count, plate_dimensions, plate_origin_at,
};
use crate::project::raw_settings::ProjectSettingsRaw;
use crate::{ConfigOverrides, SliceError};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CliPlatePlacement {
    Unchanged,
    Translated,
    Arranged,
}

fn empty_import_error() -> SliceError {
    // Model::read_from_file (Model.cpp:500–501).
    SliceError::EmptySelectedPlate
}

impl Project {
    pub fn cli_plate_count(&self) -> usize {
        let len = self.plates.len();
        if len == 0 && !self.objects.is_empty() {
            1
        } else {
            len
        }
    }

    pub(crate) fn validate_plate_selection(
        &self,
        selection: i32,
        bbl_family: bool,
    ) -> Result<u32, SliceError> {
        let total = self.cli_plate_count();
        if selection < 0 || (bbl_family && selection as usize > total) {
            return Err(SliceError::InvalidPlateSelection { selection, total });
        }
        Ok(selection as u32)
    }

    /// Evaluates downward targets against imported plates (`OrcaSlicer.cpp:4823-4894`).
    pub fn check_downward(
        &self,
        selection: i32,
        machines: &[crate::DownwardMachine],
    ) -> Vec<String> {
        let selected = u32::try_from(selection).ok().filter(|&id| id != 0);
        let mut report = Vec::new();
        crate::downward::check_project(
            self,
            selected,
            (!machines.is_empty()).then_some((machines, &mut report)),
        );
        report
    }

    pub(crate) fn apply_fresh_plate_map_mode(&mut self) {
        // PartPlate::init (PartPlate.cpp:264) initializes each new plate's mode.
        self.settings.project.gcode.filament_map_mode = crate::ProjectFilamentMapMode::AutoForFlush;
    }

    pub(crate) fn apply_cli_filament_maps(
        &mut self,
        overrides: &crate::ConfigOverrides,
        new_extruder_count: usize,
    ) -> Result<(), SliceError> {
        super::super::plate_config::apply_cli_filament_maps(
            &mut self.settings,
            &mut self.documents.project_settings_raw,
            overrides,
            new_extruder_count,
        )?;
        if overrides.cli_print_options {
            let filament_count = self.cli_filament_count();
            let project = &mut self.settings.project;
            crate::options::normalize_cli_filament_map(
                &mut project.gcode.filament_map,
                filament_count,
                new_extruder_count == 1,
            );
        }
        Ok(())
    }

    /// `OrcaSlicer.cpp:6924–6926` applies `m_extra_config` again over the plate config, without
    /// recording preset edits. `filament_colour` has left `m_extra_config` by then (`:3872`).
    pub(crate) fn reapply_plate_cli_overrides(
        &mut self,
        overrides: &ConfigOverrides,
    ) -> Result<(), SliceError> {
        let values: BTreeMap<_, _> = overrides
            .raw_entries()
            .filter(|(key, _)| *key != "filament_colour")
            .map(|(key, value)| (key.clone(), value))
            .collect();
        deserialize_config_values_ref_with_overrides(&values, overrides)
            .map_err(SliceError::InvalidInput)?
            .apply_present(&mut self.settings);
        for (key, value) in values {
            let raw = &mut self.documents.project_settings_raw;
            let global = raw.get(&key).cloned();
            raw.insert(key.clone(), value);
            self.cli_plate_replaced.push((key, global));
        }
        Ok(())
    }

    /// The settings of the whole project, without the values of the sliced plate.
    pub(crate) fn cli_global_settings_raw(&self) -> ProjectSettingsRaw {
        let mut raw = self.documents.project_settings_raw.clone();
        for (key, global) in &self.cli_plate_replaced {
            match global {
                Some(value) => raw.insert(key.clone(), value.clone()),
                None => raw.remove(key),
            }
        }
        raw
    }

    pub(crate) fn apply_assembly_plate_settings(
        &mut self,
        overrides: Option<&ConfigOverrides>,
    ) -> Result<bool, SliceError> {
        let Some(settings) = self
            .plates
            .first()
            .map(|plate| &plate.assembly_settings)
            .filter(|settings| !settings.as_map().is_empty())
        else {
            return Ok(false);
        };
        let mut raw = self.documents.project_settings_raw.clone();
        raw.extend_raw(settings);
        if let Some(overrides) = overrides {
            // OrcaSlicer.cpp:6924–6926 reapplies CLI values without recording preset edits.
            raw.extend(
                overrides
                    .raw_entries()
                    .map(|(key, value)| (key.clone(), value)),
            );
        }
        let no_overrides = ConfigOverrides::default();
        self.apply_project_config_with_legacy_overrides(
            raw,
            &no_overrides,
            overrides.unwrap_or(&no_overrides),
            true,
        )?;
        Ok(true)
    }

    /// The selected plate's grid origin (`PartPlateList::compute_origin`,
    /// `PartPlate.cpp:3914-3921`). Zero for unselected projects.
    pub(crate) fn plate_origin(&self) -> (f64, f64) {
        self.plate_origin
    }

    /// Model::curr_plate_index, consumed by GCode.cpp:7276 wipe-tower options.
    pub(crate) fn current_plate_index(&self) -> usize {
        self.curr_plate_index as usize
    }

    /// `PartPlateList::get_curr_plate()->get_index()` (`OrcaSlicer.cpp:8038`).
    pub(crate) fn partplate_curr_index(&self) -> u32 {
        self.partplate_curr_index
    }

    pub(crate) fn set_partplate_curr_index(&mut self, index: u32) {
        self.partplate_curr_index = index;
    }

    /// `bbs_3mf.cpp:2433,4635`, `PartPlate.cpp:4353,8553`: active plate name
    /// from `plater_name` metadata matched by 1-based `plater_id` (falling back
    /// to `current_plate_index()`).
    pub(crate) fn current_plate_name(&self) -> &str {
        let index = self.current_plate_index();
        let target_id = (index + 1).to_string();
        let plates = &self.documents.model_settings.plates;
        let plate = plates
            .iter()
            .rfind(|plate| {
                plate
                    .metadata
                    .iter()
                    .any(|item| item.key == "plater_id" && item.value == target_id)
            })
            .or_else(|| plates.get(index));
        plate
            .and_then(|plate| {
                plate
                    .metadata
                    .iter()
                    .rfind(|item| item.key == "plater_name")
            })
            .map_or("", |item| item.value.as_str())
    }

    /// Check for an empty model at import, before processing the saved settings.
    /// Only an existing positive selection limits the objects assembled by the
    /// importer (bbs_3mf.cpp:2203–2222,2503–2516).
    pub fn check_selected_import(&self, plate_id: u32) -> Result<(), SliceError> {
        if (1..=self.plates.len()).contains(&(plate_id as usize))
            && let Some(plate) = self.plates.iter().find(|plate| plate.id() == plate_id)
            && !self
                .objects
                .iter()
                .any(|object| plate.lists_object(object.id()) && !object.volumes().is_empty())
        {
            return Err(empty_import_error());
        }
        Ok(())
    }

    /// Projects slice one plate at a time (OrcaSlicer exports `plate_<n>.gcode`
    /// per plate). Returns a view containing only the instances of `plate`
    /// (the first plate when `None`), selected as `Model::curr_plate_index`.
    pub fn select_plate(&self, plate: Option<u32>) -> Result<Self, SliceError> {
        self.plate_view(
            plate.unwrap_or_else(|| self.first_plate_id()),
            plate.is_some(),
        )
    }

    pub(crate) fn plate_view(
        &self,
        plate_id: u32,
        selected_import: bool,
    ) -> Result<Self, SliceError> {
        self.plate_view_with_scope(plate_id, selected_import, false)
    }

    /// `--slice 0` (`OrcaSlicer.cpp:1758,6560`): keep every loaded instance so
    /// `Model::update_print_volume_state(build_volume)` classifies membership
    /// geometrically against the plate's build volume.
    pub(crate) fn cli_plate_view(
        &self,
        plate_id: u32,
        selected_import: bool,
    ) -> Result<Self, SliceError> {
        self.plate_view_with_scope(plate_id, selected_import, !selected_import)
    }

    fn plate_view_with_scope(
        &self,
        plate_id: u32,
        selected_import: bool,
        all_loaded: bool,
    ) -> Result<Self, SliceError> {
        let plate_count = self.plates.len();
        let index = self
            .plates
            .iter()
            .position(|plate| plate.id() == plate_id)
            .ok_or(SliceError::MissingProjectPlate(plate_id))?;
        let identity = self.plates[index]
            .instances()
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>();
        // `--slice N`: the importer keeps every instance of each object the plate lists
        // (`bbs_3mf.cpp:2215-2221` at v2.5.0-beta `345efec64`); `Print::apply`'s `is_printable()`
        // then prints the ones inside the plate's volume. `--slice 0` keeps every loaded instance
        // for `update_print_volume_state(build_volume)` (`OrcaSlicer.cpp:6560`).
        let mut objects = match (selected_import, all_loaded) {
            (true, _) => self.selected_import_objects(&self.plates[index]),
            (false, true) => self.objects.clone(),
            (false, false) => self.all_import_plate_objects(index, &identity),
        };
        objects.retain(|object| !object.instances.is_empty());
        // Model.cpp:500–501 rejects an empty imported model. A globally loaded
        // model can have an empty plate, checked later at OrcaSlicer.cpp:6562.
        if objects.is_empty() && (selected_import || self.objects.is_empty()) {
            return Err(empty_import_error());
        }
        let documents = self.documents.clone_shallow();
        // The plate's own config entries (stored as `model_settings.config`
        // plate metadata) are applied over the project settings
        // (`OrcaSlicer.cpp:5979` `new_print_config.apply(*part_plate->config())`;
        // keys listed in `BBS_3MF_Importer`, `bbs_3mf.cpp:4418-4565`).
        let cli_report_settings = if self.plate_view {
            self.cli_report_settings
        } else {
            let mut global = self.settings.clone();
            crate::options::project_fdm_normalization::normalize_fdm_1(
                &mut global,
                &self.documents.project_settings_raw,
            );
            (
                global.process.object.layer_height.0 as f32,
                global.process.region.wall_loops.0,
                global.process.region.sparse_infill_density.0 as f32,
            )
        };
        let mut settings = self.settings.clone();
        let source_index = if self.plate_view {
            self.curr_plate_index as usize
        } else {
            index
        };
        if let Some(plate_settings) = self.documents.model_settings.plates.get(source_index) {
            super::super::plate_config::apply_plate_config_overrides(
                &mut settings,
                &plate_settings.metadata,
            );
        }
        Ok(Self {
            models: self.models.clone(),
            objects,
            plates: vec![self.plates[index].clone()],
            settings,
            documents,
            import_scope: match self.import_scope {
                ImportScope::All | ImportScope::Plate(_) if selected_import => {
                    ImportScope::Plate(plate_id)
                }
                scope => scope,
            },
            plate_view: true,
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
            plate_origin: if self.plate_view {
                self.plate_origin
            } else {
                plate_origin_at(
                    index,
                    compute_colum_count(plate_count),
                    self.merged_saved_plate_size
                        .map_or_else(|| plate_dimensions(&self.settings), |[w, d, _]| (w, d)),
                )
            },
            plates_custom_gcodes: self.plates_custom_gcodes.clone(),
            // OrcaSlicer.cpp:5690 `model.curr_plate_index = index`.
            curr_plate_index: source_index as i32,
            partplate_curr_index: self.partplate_curr_index,
            next_object_id: self.next_object_id,
            next_volume_id: self.next_volume_id,
            cli_used_filaments: self.cli_used_filaments.clone(),
            cli_filament_count: self.cli_filament_count,
            cli_plate_replaced: self.cli_plate_replaced.clone(),
            cli_report_settings,
        })
    }

    fn all_import_plate_objects(
        &self,
        index: usize,
        identity: &std::collections::BTreeSet<[u32; 3]>,
    ) -> Vec<super::ProjectObject> {
        let plate_pairs: std::collections::BTreeSet<_> = self.plates[index]
            .instances()
            .iter()
            .map(|id| (id[0], id[1]))
            .collect();
        let any_plate_pairs: std::collections::BTreeSet<_> = self
            .plates
            .iter()
            .flat_map(|plate| plate.instances().iter().map(|id| (id[0], id[1])))
            .collect();
        let mut objects = self.objects.clone();
        for object in &mut objects {
            object.instances.retain(|instance| {
                let pair = (instance.object_id(), instance.instance_id());
                match instance.saved_identify_id() {
                    Some(label) => identity.contains(&[pair.0, pair.1, label]),
                    // All-import views retain unassigned instances for the volume gate,
                    // while instances assigned to another plate stay on that plate.
                    None => plate_pairs.contains(&pair) || !any_plate_pairs.contains(&pair),
                }
            });
        }
        objects
    }
}
