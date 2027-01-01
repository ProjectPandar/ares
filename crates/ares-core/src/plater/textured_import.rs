//! Applying the coloured-import dialog result to the plater
//! (`Plater.cpp:15948-16083`): new physical filaments, remapped matches,
//! painted mesh and the object/part base extruder.

use std::collections::BTreeMap;

use super::{NewSlot, PlaterSession, SlotChange, SlotEdit};
use crate::{
    ProjectVolumeType, SliceError,
    texture_import::{
        FilamentKind, FilamentMatch, PaintedMesh, TexturedMatchState, apply_painted_mesh_to_volume,
        compact_used_virtual_filaments,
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
        let slots = self.filament_slots();
        let existing_physical = slots.slots.iter().filter(|slot| !slot.is_mixed).count();
        if state.existing_count > slots.slots.len() {
            return Err(SliceError::InvalidInput(
                "The filament mapping does not fit the project.".into(),
            ));
        }
        let mut state = state.clone();
        compact_used_virtual_filaments(&mut state);
        let mut added_filaments = Vec::new();
        let mut new_physical_order = 0usize;
        let mut dialog_to_final: Vec<Option<usize>> = vec![None; state.kinds.len()];
        for (index, &kind) in state.kinds.iter().enumerate() {
            match kind {
                FilamentKind::ExistingPhysical => dialog_to_final[index] = Some(index),
                FilamentKind::ExistingMixed => {}
                FilamentKind::NewPhysical => {
                    let hex = state
                        .hexes
                        .get(index)
                        .ok_or(SliceError::InvalidInput("Missing filament colour".into()))?;
                    self.add_custom_physical_filament(hex)?;
                    added_filaments.push(hex.clone());
                    dialog_to_final[index] = Some(existing_physical + new_physical_order);
                    new_physical_order += 1;
                }
                FilamentKind::NewMixed => {}
            }
        }
        let new_physical_count = added_filaments.len();
        for (index, &kind) in state.kinds.iter().enumerate() {
            if kind == FilamentKind::ExistingMixed {
                dialog_to_final[index] = Some(index + new_physical_count);
            }
        }
        let mut remapped: Vec<FilamentMatch> = state.matches.clone();
        for matching in &mut remapped {
            let Some(index) = matching.filament_index else {
                continue;
            };
            if let Some(&color) = state.colors.get(index) {
                matching.filament_color = color;
            }
            matching.filament_index = dialog_to_final.get(index).copied().flatten();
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
