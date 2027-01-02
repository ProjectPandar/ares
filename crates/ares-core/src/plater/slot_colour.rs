//! The filament slot colour picker's edit (`PlaterPresetComboBox::sync_colour_config`,
//! `slic3r/GUI/PresetComboBoxes.cpp:1629-1663`). See `docs/architecture/web-slot-colour-picker.md`.

use super::{FilamentSlots, PlaterSession, SlotChange};
use crate::SliceError;

/// `ColorPickerDialog`'s most gradient colours for a filament (`ColorPickerDialog.hpp:23-44`).
const MAX_GRADIENT_COLOURS: usize = 7;

/// A slot edit kept for slicing and saving, in the order it was made; undo leaves it.
#[derive(Clone, Debug)]
pub(crate) enum SlotEdit {
    Slots(SlotChange),
    /// A physical slot inserted with an explicit colour (`Sidebar::add_custom_filament`).
    SlotsWithColour(SlotChange, String),
    Colour(SlotColour, bool),
    Mixed(super::MixedEdit),
    Flush(super::FlushEdit),
    /// A recalculation after a preset change, of a 0-based slot or of every slot.
    Recalculate(Option<usize>),
    /// `auto_calc_flushing_volumes(-1, extruder_id)` after a nozzle flow switch.
    NozzleFlush {
        matrix: Vec<f64>,
        volume_types: Vec<crate::NozzleVolumeType>,
    },
}

/// A physical slot's colours as `filament_color_picker_result` writes them
/// (`ColorPickerDialog.cpp:298-311`): upper-case hex, with an opaque colour as `#RRGGBB`.
#[derive(Clone, Debug)]
pub(crate) struct SlotColour {
    /// 1-based.
    pub(crate) slot: i32,
    pub(crate) colours: Vec<String>,
    pub(crate) gradient: bool,
}

impl SlotColour {
    /// Accepts only a selection the dialog can produce: one colour for a solid, 2 to 7 for a
    /// gradient, each `#RRGGBB` or `#RRGGBBAA` (`colorpicker-model.js` `normalizeSelection`).
    fn new(slot: i32, colours: Vec<String>, gradient: bool) -> Result<Self, SliceError> {
        let counted = if gradient {
            (2..=MAX_GRADIENT_COLOURS).contains(&colours.len())
        } else {
            colours.len() == 1
        };
        let colours = colours
            .into_iter()
            .map(|colour| canonical_colour(&colour))
            .collect::<Option<Vec<_>>>()
            .filter(|_| counted)
            .ok_or_else(|| {
                SliceError::InvalidInput("The filament colour selection is invalid".into())
            })?;
        Ok(Self {
            slot,
            colours,
            gradient,
        })
    }
}

fn canonical_colour(colour: &str) -> Option<String> {
    let digits = colour.strip_prefix('#')?;
    if !matches!(digits.len(), 6 | 8) || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let mut colour = colour.to_ascii_uppercase();
    if colour.len() == 9 && colour.ends_with("FF") {
        colour.truncate(7);
    }
    Some(colour)
}

impl PlaterSession {
    /// Sets a physical slot's colours and recomputes its flush transitions
    /// (`on_filament_color_changed`, `slic3r/GUI/Plater.cpp:14082-14098`).
    pub(super) fn recolour_slot(
        &mut self,
        slot: i32,
        colours: Vec<String>,
        gradient: bool,
        recalculate: bool,
    ) -> Result<FilamentSlots, SliceError> {
        let physical = slot > 0
            && self
                .project
                .filament_slots()
                .get(slot as usize - 1)
                .is_some_and(|slot| !slot.is_mixed);
        if !physical {
            return Err(SliceError::InvalidInput(
                "Only a physical filament slot has a colour picker".into(),
            ));
        }
        let colour = SlotColour::new(slot, colours, gradient)?;
        self.project.apply_slot_colour(&colour, recalculate)?;
        self.slot_changes
            .push(SlotEdit::Colour(colour, recalculate));
        Ok(self.filament_slots())
    }
}
