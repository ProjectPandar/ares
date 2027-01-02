use super::Project;
use super::slot_options::{set_values, text};
use crate::filament_mixer::{blend_color_multi, format_mixed_components, format_mixed_ratios};
use crate::{SliceError, plater::MixedEdit};

impl Project {
    /// `edit_mixed_filament`'s writes at the slot (`Plater.cpp:5265-5336`): the components, the ratios over the
    /// percentages' sum, the four gradient keys of a result without a gradient, each grown with defaults to reach
    /// the slot, and `blend_mixed_color` of the current colours (`:4324-4333`) where the colour keys reach it.
    pub(crate) fn apply_mixed_edit(&mut self, edit: MixedEdit) -> Result<(), SliceError> {
        let slots = self.filament_slots();
        let colour = blend_color_multi(
            &edit
                .components
                .map(|slot| slots[slot as usize - 1].colour.as_str()),
            &edit.ratios,
        );
        let mut raw = self.documents.project_settings_raw.clone();
        for (key, value, grown) in [
            (
                "filament_mixed_components",
                format_mixed_components(&edit.components),
                None,
            ),
            (
                "filament_mixed_sublayer_ratios",
                format_mixed_ratios(&edit.ratios),
                None,
            ),
            ("filament_mixed_gradient", "0".to_owned(), Some("0")),
            ("filament_mixed_gradient_range", String::new(), Some("")),
            ("filament_mixed_gradient_curve", String::new(), Some("")),
            (
                "filament_mixed_gradient_per_part",
                "0".to_owned(),
                Some("0"),
            ),
            ("filament_colour", colour.clone(), None),
            ("filament_multi_colour", colour.clone(), None),
        ] {
            let mut values: Vec<_> = raw
                .get(key)
                .map(|values| {
                    (0..values.len())
                        .filter_map(|index| values.element(index).cloned())
                        .collect()
                })
                .unwrap_or_default();
            if let Some(default) = grown
                && values.len() <= edit.slot
            {
                values.resize(edit.slot + 1, text(default));
            }
            if let Some(slot) = values.get_mut(edit.slot) {
                *slot = text(value);
                set_values(&mut raw, key, values);
            }
        }
        self.refresh_slot_settings(&raw)?;
        self.documents.project_settings_raw = raw;
        Ok(())
    }
}
