//! Facts the process settings rules read from the open project or the selected filament presets
//! (`GUI_App.cpp:10553-10571`, `ConfigManipulation.cpp:635-663`).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::PlaterSession;
use super::plate_list::volume_extruders;
use crate::config_rules::facts::config_from_option_map;
use crate::config_rules::{FilamentRuleFacts, PLATE_FILAMENT_SELECTOR_KEYS};
use crate::{ProjectVolumeType, SliceError};

/// Project facts fetched when the scene changes; filament facts are the project slots'.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneRuleFacts {
    pub used_filaments: Vec<i32>,
    pub has_variable_layer: bool,
    pub filaments: Vec<FilamentRuleFacts>,
    pub mixed_filaments: Vec<bool>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRuleFacts {
    pub model_materials: Vec<String>,
    pub plate_filament_ids: BTreeMap<String, i64>,
    pub has_variable_layer: bool,
    pub filaments: Vec<FilamentRuleFacts>,
    pub mixed_filaments: Vec<bool>,
}

/// One selected/edited filament preset slot supplied by the app for `preset_bundle` facts.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SelectedFilamentFacts {
    filament_type: String,
    #[serde(default)]
    filament_soluble: bool,
    #[serde(default)]
    filament_is_support: bool,
    #[serde(default)]
    is_mixed: bool,
}

fn selected_filaments(json: &str) -> Result<Option<Vec<SelectedFilamentFacts>>, SliceError> {
    if json.trim().is_empty() {
        return Ok(None);
    }
    serde_json::from_str::<Vec<SelectedFilamentFacts>>(json)
        .map(Some)
        .map_err(|error| SliceError::InvalidInput(error.to_string()))
}

fn project_filaments(project: &crate::Project) -> (Vec<FilamentRuleFacts>, Vec<bool>) {
    let settings = project.settings();
    let gcode = &settings.filament.gcode;
    let slots = project.filament_slots();
    let count = gcode.filament_type.0.len().max(slots.len());
    let filaments = (0..count)
        .map(|index| FilamentRuleFacts {
            filament_type: gcode
                .filament_type
                .0
                .get(index)
                .cloned()
                .unwrap_or_default(),
            filament_soluble: gcode
                .filament_soluble
                .0
                .get(index)
                .map(|value| value.0)
                .unwrap_or(false),
            filament_is_support: gcode
                .filament_is_support
                .0
                .get(index)
                .map(|value| value.0)
                .unwrap_or(false),
        })
        .collect();
    let mixed = (0..count)
        .map(|index| slots.get(index).is_some_and(|slot| slot.is_mixed))
        .collect();
    (filaments, mixed)
}

impl PlaterSession {
    /// Facts the rules read when the scene changes: the filaments used by the project
    /// volumes (painted included), variable-layer-height presence and the project slots' facts.
    pub fn config_rule_scene_facts(&self) -> Result<SceneRuleFacts, SliceError> {
        let (filaments, mixed_filaments) = project_filaments(&self.project);
        let mut used = BTreeSet::new();
        for object in self.project.objects() {
            let object_filaments = object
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
            used.extend(object_filaments);
        }
        let has_variable_layer = self
            .project
            .objects()
            .iter()
            .any(|object| object.has_variable_layer_height());
        Ok(SceneRuleFacts {
            used_filaments: used.into_iter().collect(),
            has_variable_layer,
            filaments,
            mixed_filaments,
        })
    }

    /// Project-derived rule facts: filament facts of the real slots (the open project's slots, or
    /// the selected/edited filament presets supplied by the app), model filament types (painted
    /// included), plater filament slot values and the variable-layer-height flag.
    pub fn config_rule_project_facts(
        &self,
        process_config_json: &str,
        filament_facts_json: &str,
    ) -> Result<ProjectRuleFacts, SliceError> {
        let values: BTreeMap<String, Value> = serde_json::from_str(process_config_json)
            .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
        let values: BTreeMap<String, Value> = values
            .into_iter()
            .filter(|(key, _)| PLATE_FILAMENT_SELECTOR_KEYS.contains(&key.as_str()))
            .collect();
        let config = config_from_option_map(&values).map_err(SliceError::InvalidInput)?;
        let scene = self.config_rule_scene_facts()?;
        let (filaments, mixed_filaments) = match selected_filaments(filament_facts_json)? {
            Some(selected) => {
                let mixed = selected.iter().map(|slot| slot.is_mixed).collect();
                let filaments = selected
                    .into_iter()
                    .map(|slot| FilamentRuleFacts {
                        filament_type: slot.filament_type,
                        filament_soluble: slot.filament_soluble,
                        filament_is_support: slot.filament_is_support,
                    })
                    .collect();
                (filaments, mixed)
            }
            None => (scene.filaments, scene.mixed_filaments),
        };
        let types: Vec<String> = filaments
            .iter()
            .map(|filament| filament.filament_type.clone())
            .collect();
        let model_materials = scene
            .used_filaments
            .into_iter()
            .filter_map(|id| usize::try_from(id - 1).ok())
            .filter_map(|index| types.get(index))
            .filter(|kind| !kind.is_empty())
            .cloned()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let plate_filament_ids = PLATE_FILAMENT_SELECTOR_KEYS
            .iter()
            .map(|key| ((*key).to_owned(), config.option(key).int()))
            .collect();
        Ok(ProjectRuleFacts {
            model_materials,
            plate_filament_ids,
            has_variable_layer: scene.has_variable_layer,
            filaments,
            mixed_filaments,
        })
    }
}
