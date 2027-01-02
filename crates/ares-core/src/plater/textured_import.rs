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

fn remap_mixed_components(
    dialog_to_final: &[Option<usize>],
    components: &[usize],
) -> Option<Vec<i32>> {
    let mut final_components = Vec::with_capacity(components.len());
    for &component in components {
        let slot = dialog_to_final.get(component).copied().flatten()?;
        final_components.push(slot as i32 + 1);
    }
    Some(final_components)
}

fn remap_matches(
    state: &TexturedMatchState,
    dialog_to_final: &[Option<usize>],
) -> Vec<FilamentMatch> {
    let mut remapped: Vec<FilamentMatch> = state.matches.clone();
    for matching in &mut remapped {
        let Some(index) = matching.filament_index else {
            continue;
        };
        matching.filament_color = state.filaments[index].color;
        matching.filament_index = dialog_to_final[index];
    }
    remapped
}

fn minimum_extruder(painted: &PaintedMesh, matches: &[FilamentMatch]) -> Option<i32> {
    let mut color_to_filament: BTreeMap<[u8; 3], i32> = BTreeMap::new();
    for matching in matches {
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
    min_extruder
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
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

    fn add_custom_mixed_filament(
        &mut self,
        components: &[i32],
        ratios: &[i32],
    ) -> Result<(), SliceError> {
        if components.len() < 2
            || components.len() > 3
            || components.len() != ratios.len()
            || self.filament_slots().slots.len() >= 32
        {
            return Err(SliceError::InvalidInput(
                "The mixed filament does not fit the project.".into(),
            ));
        }
        let mut component_array = [0i32; 3];
        let mut ratio_array = [0i32; 3];
        component_array[..components.len()].copy_from_slice(components);
        ratio_array[..ratios.len()].copy_from_slice(ratios);
        let count = self.filament_slots().slots.len() as i32 + 1;
        let change = SlotChange::Insert {
            at: count,
            count,
            slot: NewSlot::Mixed {
                components: component_array,
                ratios: ratio_array,
                count: components.len(),
            },
        };
        self.project.apply_slot_options(change)?;
        self.remap_slot_change(change);
        self.slot_changes.push(SlotEdit::Slots(change));
        Ok(())
    }

    fn add_new_physical_filaments(
        &mut self,
        state: &TexturedMatchState,
        existing_physical: usize,
        dialog_to_final: &mut [Option<usize>],
    ) -> Result<Vec<String>, SliceError> {
        let mut added_filaments = Vec::new();
        for (index, filament) in state.filaments.iter().enumerate() {
            match filament.kind {
                FilamentKind::ExistingPhysical => dialog_to_final[index] = Some(index),
                FilamentKind::NewPhysical => {
                    let hex = &filament.hex;
                    self.add_custom_physical_filament(hex)?;
                    dialog_to_final[index] = Some(existing_physical + added_filaments.len());
                    added_filaments.push(hex.clone());
                }
                FilamentKind::ExistingMixed | FilamentKind::NewMixed => {}
            }
        }
        Ok(added_filaments)
    }

    fn add_new_mixed_filaments(
        &mut self,
        state: &TexturedMatchState,
        dialog_to_final: &mut [Option<usize>],
    ) {
        for (index, filament) in state.filaments.iter().enumerate() {
            if filament.kind != FilamentKind::NewMixed {
                continue;
            }
            let components = filament.components.as_slice();
            let ratios = filament.ratios.as_slice();
            if components.len() < 2 || components.len() != ratios.len() || components.len() > 3 {
                continue;
            }
            let Some(final_components) = remap_mixed_components(dialog_to_final, components) else {
                continue;
            };
            let final_index = self.filament_slots().slots.len();
            if self
                .add_custom_mixed_filament(&final_components, ratios)
                .is_ok()
            {
                dialog_to_final[index] = Some(final_index);
            }
        }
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
        if state.existing_count > slots.slots.len() {
            return Err(SliceError::InvalidInput(
                "The filament mapping does not fit the project.".into(),
            ));
        }
        let existing_physical = state
            .filaments
            .iter()
            .take(state.existing_count)
            .filter(|filament| filament.kind == FilamentKind::ExistingPhysical)
            .count();
        let mut state = state.clone();
        compact_used_virtual_filaments(&mut state);
        let mut dialog_to_final: Vec<Option<usize>> = vec![None; state.filaments.len()];
        let added_filaments =
            self.add_new_physical_filaments(&state, existing_physical, &mut dialog_to_final)?;
        let new_physical_count = added_filaments.len();
        for (index, filament) in state.filaments.iter().enumerate() {
            if filament.kind == FilamentKind::ExistingMixed {
                dialog_to_final[index] = Some(index + new_physical_count);
            }
        }
        self.add_new_mixed_filaments(&state, &mut dialog_to_final);
        let remapped = remap_matches(&state, &dialog_to_final);
        let min_extruder = minimum_extruder(painted, &remapped);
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
