use super::Project;
use super::slot_options::{set_values, text};
use crate::options::flush_matrix::initialize_slot;
use crate::project::raw_settings::ProjectSettingsRaw;
use crate::{SliceError, plater::SlotColour};

impl Project {
    /// `sync_colour_config` (`PresetComboBoxes.cpp:1629-1663`) writes the slot's three colour keys,
    /// each resized to reach the slot. `auto_calc_flushing_volumes(slot)` (`Plater.cpp:6988-7026`)
    /// then recomputes the slot's transitions for every nozzle.
    pub(crate) fn apply_slot_colour(
        &mut self,
        edit: &SlotColour,
        recalculate: bool,
    ) -> Result<(), SliceError> {
        let slots = self.filament_slots();
        let index = edit.slot as usize - 1;
        if slots.get(index).is_none_or(|slot| slot.is_mixed) {
            return Err(SliceError::InvalidInput(format!(
                "filament slot {} has no colour picker",
                edit.slot
            )));
        }
        let preset = &self.settings.project.preset;
        let values = [
            (
                "filament_multi_colour",
                &preset.filament_multi_colour.0,
                edit.colours.join(" "),
            ),
            (
                "filament_colour",
                &self.settings.filament.gcode.filament_colour.0,
                edit.colours[0].clone(),
            ),
            (
                "filament_colour_type",
                &preset.filament_colour_type.0,
                if edit.gradient { "0" } else { "1" }.to_owned(),
            ),
        ];
        let mut raw = self.documents.project_settings_raw.clone();
        for (key, current, value) in values {
            let mut values: Vec<_> = current.iter().map(text).collect();
            if values.len() <= index {
                values.resize(index + 1, text(""));
            }
            values[index] = text(value);
            set_values(&mut raw, key, values);
        }
        self.refresh_slot_settings(&raw)?;
        if recalculate {
            let mixed: Vec<_> = slots.iter().map(|slot| slot.is_mixed).collect();
            initialize_slot(&mut self.settings, &raw, index, &mixed);
        }
        self.store_flush_matrix(&mut raw);
        self.documents.project_settings_raw = raw;
        Ok(())
    }

    /// `Sidebar::auto_calc_flushing_volumes` (`Plater.cpp:6988-7026`): recomputes the transitions
    /// of the 0-based `slot`, or of every slot in order, for every nozzle. A mixed slot keeps its
    /// cells (`Plater.cpp:7032-7035`), and a slot past the last one recalculates nothing.
    pub(crate) fn recalculate_flush(&mut self, slot: Option<usize>) {
        let count = self.filament_slots().len();
        let slots: Vec<usize> = slot.map_or_else(|| (0..count).collect(), |slot| vec![slot]);
        self.recalculate_flush_slots(&slots);
    }

    /// Re-deserializes the typed settings from the current project raw, so edits written to
    /// `raw` after composition (such as `nozzle_volume_type`) select their variant columns.
    pub(crate) fn refresh_current_slot_settings(&mut self) -> Result<(), SliceError> {
        let raw = self.documents.project_settings_raw.clone();
        self.refresh_slot_settings(&raw)
    }

    /// Recomputes the transitions of each 0-based slot in `slots`, in order.
    pub(crate) fn recalculate_flush_slots(&mut self, slots: &[usize]) {
        let mixed: Vec<_> = self
            .filament_slots()
            .iter()
            .map(|slot| slot.is_mixed)
            .collect();
        let mut raw = std::mem::take(&mut self.documents.project_settings_raw);
        for &index in slots
            .iter()
            .filter(|&&index| mixed.get(index) == Some(&false))
        {
            initialize_slot(&mut self.settings, &raw, index, &mixed);
        }
        self.store_flush_matrix(&mut raw);
        self.documents.project_settings_raw = raw;
    }

    /// The typed settings of `raw` after a slot edit.
    pub(super) fn refresh_slot_settings(
        &mut self,
        raw: &ProjectSettingsRaw,
    ) -> Result<(), SliceError> {
        let mut typed = raw.clone();
        typed.complete_filament_variant_defaults(true)?;
        self.settings =
            crate::options::json_deserialize::deserialize_refreshed_config(typed.into_object())
                .map_err(|error| {
                    SliceError::InvalidInput(format!("invalid filament slot settings: {error}"))
                })?
                .resolve();
        Ok(())
    }

    /// Writes the typed flush matrix back to `raw`.
    pub(super) fn store_flush_matrix(&self, raw: &mut ProjectSettingsRaw) {
        let matrix = &self.settings.project.print.flush_volumes_matrix.0;
        set_values(
            raw,
            "flush_volumes_matrix",
            matrix.iter().copied().map(text).collect(),
        );
    }

    /// `filament_color_picker_value` (`PresetComboBoxes.cpp:90-104`): the slot's
    /// `filament_multi_colour` colours, else its primary colour, and whether they are a gradient.
    pub(super) fn slot_colours(&self, index: usize, primary: &str) -> (Vec<String>, bool) {
        let preset = &self.settings.project.preset;
        let mut colours: Vec<String> = preset
            .filament_multi_colour
            .0
            .get(index)
            .map(|colours| colours.split_whitespace().map(str::to_owned).collect())
            .unwrap_or_default();
        if colours.is_empty() && !primary.is_empty() {
            colours.push(primary.to_owned());
        }
        let gradient = colours.len() > 1
            && preset
                .filament_colour_type
                .0
                .get(index)
                .is_some_and(|kind| kind == "0");
        (colours, gradient)
    }
}
