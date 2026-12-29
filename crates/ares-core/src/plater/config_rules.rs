//! Facts the process settings rules read from the open project (`GUI_App.cpp:10553-10571`,
//! `ConfigManipulation.cpp:635-663`).

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value;

use super::PlaterSession;
use super::plate_list::volume_extruders;
use crate::config_rules::FilamentRuleFacts;
use crate::config_rules::facts::config_from_option_map;
use crate::{DynamicPrintConfig, ProjectVolumeType, SliceError};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRuleFacts {
    pub model_materials: Vec<String>,
    pub plate_filament_ids: BTreeMap<String, i64>,
    pub has_variable_layer: bool,
    pub filaments: Vec<FilamentRuleFacts>,
    pub mixed_filaments: Vec<bool>,
}

fn filament_types(config: &DynamicPrintConfig) -> Vec<String> {
    match config.option("filament_type") {
        crate::project_slice::gcode_emit::wipe_tower_estimate::config::ConfigValue::Strings(
            values,
        ) => values,
        _ => Vec::new(),
    }
}

fn bool_vector(config: &DynamicPrintConfig, key: &str) -> Vec<bool> {
    match config.option(key) {
        crate::project_slice::gcode_emit::wipe_tower_estimate::config::ConfigValue::Bools(
            values,
        ) => values,
        _ => Vec::new(),
    }
}

impl PlaterSession {
    /// Project-derived rule facts: filament types used by volumes (painted included), plater
    /// filament slot values and the variable-layer-height flag.
    pub fn config_rule_project_facts(
        &self,
        process_config_json: &str,
    ) -> Result<ProjectRuleFacts, SliceError> {
        let values: BTreeMap<String, Value> = serde_json::from_str(process_config_json)
            .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
        let mut wanted = vec![
            "filament_type",
            "filament_soluble",
            "filament_is_support",
            "filament_is_mixed",
        ];
        wanted.extend([
            "support_filament",
            "support_interface_filament",
            "wipe_tower_filament",
            "outer_wall_filament_id",
            "inner_wall_filament_id",
            "sparse_infill_filament_id",
            "internal_solid_filament_id",
            "top_surface_filament_id",
            "bottom_surface_filament_id",
        ]);
        let values: BTreeMap<String, Value> = values
            .into_iter()
            .filter(|(key, _)| wanted.contains(&key.as_str()))
            .collect();
        let config = config_from_option_map(&values).map_err(SliceError::InvalidInput)?;
        let types = filament_types(&config);
        let mut used = std::collections::BTreeSet::new();
        for object in self.project.objects() {
            let filaments = object
                .volumes()
                .iter()
                .filter(|volume| {
                    matches!(
                        volume.volume_type(),
                        ProjectVolumeType::ModelPart
                            | ProjectVolumeType::ParameterModifier
                            | ProjectVolumeType::SupportEnforcer
                    )
                })
                .flat_map(|volume| volume_extruders(object, volume));
            used.extend(filaments);
        }
        let model_materials = used
            .into_iter()
            .filter_map(|id| usize::try_from(id - 1).ok())
            .filter_map(|index| types.get(index))
            .filter(|kind| !kind.is_empty())
            .cloned()
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let mut plate_filament_ids = BTreeMap::new();
        for key in [
            "support_filament",
            "support_interface_filament",
            "wipe_tower_filament",
            "outer_wall_filament_id",
            "inner_wall_filament_id",
            "sparse_infill_filament_id",
            "internal_solid_filament_id",
            "top_surface_filament_id",
            "bottom_surface_filament_id",
        ] {
            plate_filament_ids.insert(key.to_owned(), config.option(key).int());
        }
        let has_variable_layer = self
            .project
            .objects()
            .iter()
            .any(|object| object.has_variable_layer_height());
        let soluble = bool_vector(&config, "filament_soluble");
        let support = bool_vector(&config, "filament_is_support");
        let filaments = types
            .iter()
            .enumerate()
            .map(|(index, kind)| FilamentRuleFacts {
                filament_type: kind.clone(),
                filament_soluble: soluble.get(index).copied().unwrap_or(false),
                filament_is_support: support.get(index).copied().unwrap_or(false),
            })
            .collect();
        let mixed_filaments = bool_vector(&config, "filament_is_mixed");
        Ok(ProjectRuleFacts {
            model_materials,
            plate_filament_ids,
            has_variable_layer,
            filaments,
            mixed_filaments,
        })
    }
}
