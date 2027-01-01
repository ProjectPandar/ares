//! Applying the coloured-import dialog result to the plater
//! (`Plater.cpp:15948-16083`): new physical filaments, remapped matches,
//! painted mesh and the object/part base extruder.

use std::collections::BTreeMap;

use super::{NewSlot, PlaterSession, SlotChange, SlotEdit};
use crate::{
    ProjectVolumeType, SliceError,
    texture_import::{
        FilamentMatch, PaintedMesh, TexturedMatchState, apply_painted_mesh_to_volume,
    },
};

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TexturedImportApplied {
    /// Final 0-based project filament indices for every painted cluster.
    pub filament_matches: Vec<FilamentMatch>,
    /// Hex colours of the physical filaments added by the import, in slot order.
    pub added_filaments: Vec<String>,
    /// The object and first model part's 1-based base extruder.
    pub extruder: Option<i32>,
}

impl PlaterSession {
    /// Adds one physical slot with an explicit colour, like
    /// `Sidebar::add_custom_filament` (`Plater.cpp:5956-6045`). New physical
    /// slots sit after the last physical slot and before any mixed slots.
    fn add_custom_physical_filament(&mut self, colour: &str) -> Result<(), SliceError> {
        let slots = self.filament_slots();
        let physical = slots.slots.iter().filter(|slot| !slot.is_mixed).count();
        if physical >= 64 {
            return Err(SliceError::InvalidInput(
                "The project supports up to 64 filaments.".into(),
            ));
        }
        let at = physical as i32 + 1;
        let count = slots.slots.len() as i32 + 1;
        let change = SlotChange::Insert {
            at,
            count,
            slot: NewSlot::Physical(""),
        };
        self.project
            .apply_slot_options_with_colour(change, Some(colour))?;
        self.remap_slot_change(change);
        self.slot_changes
            .push(SlotEdit::SlotsWithColour(change, colour.to_owned()));
        Ok(())
    }

    /// Applies the dialog result to model object `object_id`. `state` is the
    /// dialog's post-compaction match table (existing filaments first, then
    /// virtual physical filaments in slot order).
    pub fn apply_textured_mesh_import(
        &mut self,
        object_id: u32,
        painted: &PaintedMesh,
        state: &TexturedMatchState,
    ) -> Result<TexturedImportApplied, SliceError> {
        let object_index = self
            .project
            .objects
            .iter()
            .position(|object| object.id() == object_id)
            .ok_or_else(|| SliceError::InvalidInput("No such object".into()))?;
        let existing_physical = self
            .filament_slots()
            .slots
            .iter()
            .filter(|slot| !slot.is_mixed)
            .count();
        if state.existing_count > existing_physical {
            return Err(SliceError::InvalidInput(
                "The filament mapping does not fit the project.".into(),
            ));
        }
        let mut added_filaments = Vec::new();
        for index in state.existing_count..state.colors.len() {
            let hex = state
                .hexes
                .get(index)
                .ok_or_else(|| SliceError::InvalidInput("Missing filament colour".into()))?;
            self.add_custom_physical_filament(hex)?;
            added_filaments.push(hex.clone());
        }
        let map_index = |index: usize| -> Option<usize> {
            if index < state.existing_count {
                Some(index)
            } else if index < state.colors.len() {
                Some(existing_physical + index - state.existing_count)
            } else {
                None
            }
        };
        let mut remapped: Vec<FilamentMatch> = state
            .matches
            .iter()
            .cloned()
            .map(|mut matching| {
                matching.filament_index = matching.filament_index.and_then(map_index);
                matching
            })
            .collect();
        for matching in &mut remapped {
            let Some(index) = matching.filament_index else {
                continue;
            };
            let Some(color) = state.colors.get(if index < existing_physical {
                index
            } else {
                state.existing_count + (index - existing_physical)
            }) else {
                continue;
            };
            matching.filament_color = *color;
        }
        let mut color_to_filament: BTreeMap<[u8; 3], i32> = BTreeMap::new();
        for matching in &remapped {
            if matching.cluster_index < painted.cluster_colors.len()
                && let Some(index) = matching.filament_index
            {
                color_to_filament.insert(
                    painted.cluster_colors[matching.cluster_index],
                    (index + 1) as i32,
                );
            }
        }
        let mut min_extruder: Option<i32> = None;
        for color in &painted.face_colors {
            if let Some(&slot) = color_to_filament.get(color)
                && min_extruder.is_none_or(|current| slot < current)
            {
                min_extruder = Some(slot);
            }
        }
        let object = &mut self.project.objects[object_index];
        let target_index = object
            .volumes
            .iter()
            .position(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
            .ok_or_else(|| SliceError::InvalidInput("No model part to paint".into()))?;
        if !apply_painted_mesh_to_volume(painted, &remapped, &mut object.volumes[target_index]) {
            return Err(SliceError::InvalidInput(
                "The painted mesh could not be applied.".into(),
            ));
        }
        if let Some(extruder) = min_extruder {
            object.volumes[target_index].set_filament(Some(extruder));
            object.set_filament(Some(extruder));
        }
        object.ensure_on_bed();
        Ok(TexturedImportApplied {
            filament_matches: remapped,
            added_filaments,
            extruder: min_extruder,
        })
    }
}
