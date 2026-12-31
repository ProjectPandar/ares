use super::PlaterSession;
use crate::{
    SliceError,
    filament_mixer::{blend_color_multi, format_mixed_components, format_mixed_ratios},
    profiles::VendorType,
};
use serde::{Deserialize, Serialize};
const MAX_SLOTS: usize = 64; // libslic3r.h:70
const ADD_COLOURS: [&str; 16] = [
    "#00C1AE", "#F4E2C1", "#ED1C24", "#00FF7F", "#F26722", "#FFEB31", "#7841CE", "#115877",
    "#ED1E79", "#2EBDEF", "#345B2F", "#800080", "#FA8173", "#800000", "#F7B763", "#A4C41E",
];
/// An edit of the ordered project palette. Slot IDs are 1-based, in the order before the edit.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FilamentSlotEdit {
    Add,
    /// Add Mixed Filament's OK (`create_mixed_filament_from_result`, `Plater.cpp:5042-5139`): two physical
    /// slots and their whole percentages.
    AddMixed {
        components: [i32; 2],
        ratios: [i32; 2],
    },
    /// Edit Mixed Filament's OK (`Sidebar::edit_mixed_filament`, `Plater.cpp:5188-5343`): a two-component mixed
    /// slot's new physical slots and whole percentages, written in place.
    EditMixed {
        slot: i32,
        components: [i32; 2],
        ratios: [i32; 2],
    },
    Delete {
        slot: i32,
    },
    Merge {
        source: i32,
        target: i32,
        #[serde(default)]
        confirmed: bool,
    },
    /// The colour picker's selection for a physical slot: one colour, or 2 to 7 gradient colours.
    Colour {
        slot: i32,
        colours: Vec<String>,
        gradient: bool,
    },
    /// A colour change when auto flushing volume recalculation is disabled.
    ColourKeepFlush {
        slot: i32,
        colours: Vec<String>,
        gradient: bool,
    },
    /// The Flushing volumes dialog's OK: a p x p matrix over the physical slots and a multiplier
    /// per nozzle.
    Flush {
        matrices: Vec<Vec<f64>>,
        multipliers: Vec<f64>,
    },
    /// `auto_calc_flushing_volumes` after a preset change (`Plater.cpp:6988-7026`): the slot's
    /// transitions, or every slot's without one.
    Recalculate {
        slot: Option<i32>,
    },
    /// The caller's selection took over [`FlushingVolumes::stored`](crate::FlushingVolumes), so it
    /// holds the edits made so far.
    TakenOver,
    /// Other presets replace the opened project's own, whose slot edits wait for them.
    LeaveProject,
    /// The opened project's own presets are selected again.
    ReturnToProject,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilamentSlot {
    pub preset: String,
    pub colour: String,
    /// `filament_multi_colour`, else the primary colour (`PresetComboBoxes.cpp:90-104`).
    pub colours: Vec<String>,
    /// `filament_colour_type` "0" with more than one colour.
    pub gradient: bool,
    pub is_mixed: bool,
    /// A mixed slot's `filament_mixed_gradient`.
    pub mixed_gradient: bool,
    /// A mixed slot's `filament_mixed_gradient_range`.
    pub mixed_gradient_range: String,
    /// A mixed slot's `filament_mixed_gradient_curve`.
    pub mixed_gradient_curve: String,
    /// A mixed slot's `filament_mixed_gradient_per_part`.
    pub mixed_gradient_per_part: bool,
    /// A gradient slot's display order reverses when the range's end is not below its start
    /// (`Plater.cpp:4521-4529`).
    pub mixed_gradient_reversed: bool,
    /// A mixed gradient slot's vertical fade, bottom-to-top (`mixed_gradient_ramp`).
    pub gradient_ramp: Vec<String>,
    pub components: Vec<i32>,
    /// A mixed slot's component percentages as its row shows them.
    pub percentages: Vec<i32>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilamentSlots {
    pub slots: Vec<FilamentSlot>,
    pub can_add: bool,
    /// `Sidebar::add_mixed_filament`'s guard (`Plater.cpp:5169-5186`): two physical slots, fewer than 64 slots.
    pub can_add_mixed: bool,
    pub can_remove: bool,
    pub edited: bool,
    pub palette: SlotPalette,
}
/// The session's stored colour keys, which `export_selections` (`PresetBundle.cpp:4264-4273`)
/// writes verbatim.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SlotPalette {
    pub filament_colour: Vec<String>,
    pub filament_multi_colour: Vec<String>,
    pub filament_colour_type: Vec<String>,
}
#[derive(Clone, Copy, Debug)]
pub(crate) enum SlotChange {
    /// `count` is the new number of slots, mixed ones included.
    Insert {
        at: i32,
        count: i32,
        slot: NewSlot,
    },
    Remove {
        at: i32,
        replacement: Option<i32>,
    },
}
/// The slot an insert adds: a physical filament of a palette colour, or a mixed filament of two physical slots.
#[derive(Clone, Copy, Debug)]
pub(crate) enum NewSlot {
    Physical(&'static str),
    Mixed {
        components: [i32; 2],
        ratios: [i32; 2],
    },
}
impl NewSlot {
    /// The 0-based slot whose preset and per-filament values the new slot takes: the last
    /// physical slot (`set_num_filaments`, `PresetBundle.cpp:4612-4618`, v2.5.5), or a mixed
    /// slot's first component (`Plater.cpp:5126-5127`).
    pub(crate) fn source(
        self,
        old_count: usize,
        is_mixed: impl Fn(usize) -> bool,
    ) -> Option<usize> {
        match self {
            Self::Physical(_) => {
                let mut slot = old_count.checked_sub(1)?;
                while slot > 0 && is_mixed(slot) {
                    slot -= 1;
                }
                Some(slot)
            }
            Self::Mixed { components, .. } => Some(components[0] as usize - 1),
        }
    }
    /// A mixed slot's colour is `blend_mixed_color` of its components' colours (`Plater.cpp:4324-4333`).
    pub(crate) fn colour(self, slots: &[FilamentSlot]) -> String {
        match self {
            Self::Physical(colour) => colour.to_owned(),
            Self::Mixed { components, ratios } => {
                let colours = components.map(|slot| slots[slot as usize - 1].colour.as_str());
                blend_color_multi(&colours, &ratios)
            }
        }
    }

    /// The mixed keys `create_mixed_filament_from_result` writes; the gradient keys keep their defaults.
    pub(crate) fn mixed_value(self, key: &str) -> Option<String> {
        let Self::Mixed { components, ratios } = self else {
            return None;
        };
        match key {
            "filament_is_mixed" => Some("1".to_owned()),
            "filament_mixed_components" => Some(format_mixed_components(&components)),
            "filament_mixed_sublayer_ratios" => Some(format_mixed_ratios(&ratios)),
            _ => None,
        }
    }
}

impl SlotChange {
    pub(crate) fn at(self) -> i32 {
        match self {
            Self::Insert { at, .. } | Self::Remove { at, .. } => at,
        }
    }

    pub(crate) fn inserted(self) -> Option<NewSlot> {
        match self {
            Self::Insert { slot, .. } => Some(slot),
            Self::Remove { .. } => None,
        }
    }

    pub(crate) fn surviving(self, slot: i32) -> Option<i32> {
        match self {
            Self::Insert { at, .. } => Some(slot + i32::from(slot >= at)),
            Self::Remove { at, .. } if slot == at => None,
            Self::Remove { at, .. } => Some(slot - i32::from(slot > at)),
        }
    }

    pub(crate) fn assignment(self, slot: i32, default: i32) -> i32 {
        self.surviving(slot).unwrap_or(match self {
            Self::Remove { replacement, .. } => replacement.unwrap_or(default),
            Self::Insert { .. } => default,
        })
    }

    pub(crate) fn previous_index(self, index: usize) -> Option<usize> {
        let slot = index as i32 + 1;
        match self {
            Self::Insert { at, .. } if at == slot => None,
            Self::Insert { at, .. } => Some(index - usize::from(slot > at)),
            Self::Remove { at, .. } => Some(index + usize::from(slot >= at)),
        }
    }

    /// A plate's filament order after the change (`PartPlate.cpp:5683-5752`). A first layer that is
    /// empty or starts with 0 is automatic and stays.
    pub(crate) fn remap_order(self, order: &mut Vec<i32>, first_layer: bool) {
        if first_layer && order.first().is_none_or(|&slot| slot == 0) {
            return;
        }
        match self {
            Self::Remove { at, .. } => {
                order.retain(|&slot| slot != at);
                for slot in order {
                    *slot -= i32::from(*slot > at);
                }
            }
            Self::Insert { at, count, .. } if at == count => {
                let cut = order.len() > count as usize;
                if cut {
                    order.retain(|&slot| slot <= count);
                }
                // A range that was cut is filled in the same call; the first layer is not.
                if !(first_layer && cut) {
                    order.extend(order.len() as i32 + 1..=count);
                }
            }
            // Before mixed slots, references keep to their slots
            // (`docs/architecture/web-physical-filament-slots.md`).
            Self::Insert { at, .. } => {
                for slot in order.iter_mut() {
                    *slot += i32::from(*slot >= at);
                }
                order.push(at);
            }
        }
    }

    /// A plate's per-filament map after the change: `new` is the added slot's value, and `fill`
    /// extends a short map (`PartPlate.cpp:5883-5952`).
    pub(crate) fn remap_map(self, map: &mut Vec<i32>, new: i32, fill: i32) {
        match self {
            Self::Insert { at, count, .. } => {
                if at == count {
                    map.push(new);
                } else {
                    map.resize(count as usize - 1, fill);
                    map.insert(at as usize - 1, new);
                }
                map.resize(count as usize, fill);
            }
            Self::Remove { at, .. } if at as usize <= map.len() => {
                map.remove(at as usize - 1);
            }
            Self::Remove { .. } => {}
        }
    }
}

impl PlaterSession {
    pub fn filament_slots(&self) -> FilamentSlots {
        let slots = self.project.filament_slots();
        let editable = self
            .project
            .settings()
            .printer
            .gcode
            .single_extruder_multi_material
            .0
            || self.vendor_type == VendorType::MarlinBbl;
        let physical = slots.iter().filter(|slot| !slot.is_mixed).count();
        let settings = self.project.settings();
        let preset = &settings.project.preset;
        FilamentSlots {
            can_add: editable && slots.len() < MAX_SLOTS,
            can_add_mixed: physical >= 2 && slots.len() < MAX_SLOTS,
            can_remove: editable && physical > 1,
            // A recalculation writes only the flush matrix (`Plater.cpp:7127`), not the slots.
            edited: self.slot_changes.iter().any(|edit| {
                !matches!(
                    edit,
                    super::SlotEdit::Recalculate(_) | super::SlotEdit::NozzleFlush { .. }
                )
            }),
            slots,
            palette: SlotPalette {
                filament_colour: settings.filament.gcode.filament_colour.0.clone(),
                filament_multi_colour: preset.filament_multi_colour.0.clone(),
                filament_colour_type: preset.filament_colour_type.0.clone(),
            },
        }
    }

    pub fn edit_filament_slots(
        &mut self,
        edit: FilamentSlotEdit,
    ) -> Result<FilamentSlots, SliceError> {
        let edit = match edit {
            FilamentSlotEdit::Colour {
                slot,
                colours,
                gradient,
            } => return self.recolour_slot(slot, colours, gradient, true),
            FilamentSlotEdit::ColourKeepFlush {
                slot,
                colours,
                gradient,
            } => return self.recolour_slot(slot, colours, gradient, false),
            FilamentSlotEdit::Flush {
                matrices,
                multipliers,
            } => return self.store_flushing_volumes(matrices, multipliers),
            FilamentSlotEdit::Recalculate { slot } => return self.recalculate_flush(slot),
            FilamentSlotEdit::TakenOver => return Ok(self.take_over_slots()),
            FilamentSlotEdit::LeaveProject => return Ok(self.leave_project_slots()),
            FilamentSlotEdit::ReturnToProject => return Ok(self.return_to_project_slots()),
            FilamentSlotEdit::EditMixed {
                slot,
                components,
                ratios,
            } => return self.edit_mixed_slot(slot, components, ratios),
            edit => edit,
        };
        let view = self.filament_slots();
        let physical = |slot: i32| {
            slot > 0
                && view
                    .slots
                    .get(slot as usize - 1)
                    .is_some_and(|slot| !slot.is_mixed)
        };
        let count = view.slots.len() as i32 + 1;
        let change = match edit {
            FilamentSlotEdit::Add if view.can_add => SlotChange::Insert {
                at: view.slots.iter().filter(|slot| !slot.is_mixed).count() as i32 + 1,
                count,
                slot: NewSlot::Physical(ADD_COLOURS[self.next_filament_colour % ADD_COLOURS.len()]),
            },
            FilamentSlotEdit::AddMixed { components, ratios }
                if view.can_add_mixed
                    && components.into_iter().all(physical)
                    && components[0] != components[1]
                    && ratios.iter().all(|ratio| (10..=90).contains(ratio))
                    && ratios[0] + ratios[1] == 100 =>
            {
                SlotChange::Insert {
                    at: count,
                    count,
                    slot: NewSlot::Mixed { components, ratios },
                }
            }
            FilamentSlotEdit::Delete { slot } if view.can_remove && physical(slot) => {
                SlotChange::Remove {
                    at: slot,
                    replacement: None,
                }
            }
            FilamentSlotEdit::Merge {
                source,
                target,
                confirmed,
            } if view.can_remove
                && physical(source)
                && source != target
                && (1..=view.slots.len() as i32).contains(&target) =>
            {
                // Plater.cpp:5897–5929 warns before removing a component of the target.
                if !confirmed && view.slots[target as usize - 1].components.contains(&source) {
                    return Err(SliceError::InvalidInput(
                        "Merging would remove a component of the target mixed filament".into(),
                    ));
                }
                SlotChange::Remove {
                    at: source,
                    replacement: Some(target - i32::from(target > source)),
                }
            }
            _ => {
                return Err(SliceError::InvalidInput(
                    "Filament slot edit is not available".into(),
                ));
            }
        };
        self.project.apply_slot_options(change)?;
        self.project.remap_slot_references(change);
        let plates = &mut self.plates.plates;
        for sequences in plates
            .iter_mut()
            .filter_map(|plate| plate.sequences.as_mut())
        {
            change.remap_order(&mut sequences.first_layer, true);
            for range in &mut sequences.other_layers {
                change.remap_order(&mut range.order, false);
            }
        }
        for grouping in plates
            .iter_mut()
            .filter_map(|plate| plate.grouping.as_mut())
        {
            if let Some(maps) = &mut grouping.maps {
                change.remap_map(maps, 1, 1);
            }
        }
        for slot in self.filament_edits.values_mut().flatten() {
            *slot = change.assignment(*slot, 1);
        }
        for (key, paint) in &mut self.paint_edits {
            if key.2 != crate::PaintChannel::Color {
                continue;
            }
            paint.remap_states(|state| {
                u8::try_from(change.assignment(i32::from(state), 0)).unwrap_or_default()
            });
        }
        self.slot_changes.push(super::SlotEdit::Slots(change));
        self.slot_remaps.push(change);
        if matches!(edit, FilamentSlotEdit::Add) {
            self.next_filament_colour += 1;
        }
        Ok(self.filament_slots())
    }
}
