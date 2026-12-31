use super::Project;
use super::slot_options::{set_values, text};
use crate::filament_mixer::{blend_color_multi, format_mixed_components, format_mixed_ratios};
use crate::project::raw_settings::RawConfigValue;
use crate::{SliceError, plater::MixedEdit};

impl Project {
    /// `Sidebar::update_mixed_filament_list` (`Plater.cpp:4470-4518`): a mixed slot's colour is
    /// the blend of its components' current colours, written back to `filament_colour` and, when
    /// present, `filament_multi_colour`.
    pub(crate) fn sync_mixed_filament_colours(&mut self) -> Result<(), SliceError> {
        let raw = &self.documents.project_settings_raw;
        let Some(RawConfigValue::List(flags)) = raw.get("filament_is_mixed") else {
            return Ok(());
        };
        let Some(RawConfigValue::List(components)) = raw.get("filament_mixed_components") else {
            return Ok(());
        };
        let Some(RawConfigValue::List(ratios)) = raw.get("filament_mixed_sublayer_ratios") else {
            return Ok(());
        };
        let Some(RawConfigValue::List(colours)) = raw.get("filament_colour") else {
            return Ok(());
        };
        let is_mixed: Vec<bool> = flags
            .iter()
            .map(|flag| matches!(flag.token().as_deref(), Some("1" | "true")))
            .collect();
        let physical: Vec<String> = colours
            .iter()
            .take(is_mixed.iter().filter(|&&mixed| !mixed).count())
            .filter_map(|value| value.token())
            .collect();
        let mut updated = self.documents.project_settings_raw.clone();
        let mut changed = false;
        let mut next_colours = colours.clone();
        let mut next_multi = match raw.get("filament_multi_colour") {
            Some(RawConfigValue::List(values)) => Some(values.clone()),
            _ => None,
        };
        for (index, mixed) in is_mixed.iter().enumerate() {
            if !mixed {
                continue;
            }
            let parsed_components = components
                .get(index)
                .and_then(RawConfigValue::token)
                .map(|text| {
                    text.split(',')
                        .filter_map(|item| item.trim().parse::<usize>().ok())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let parsed_ratios = ratios
                .get(index)
                .and_then(RawConfigValue::token)
                .map(|text| {
                    text.split(',')
                        .filter_map(|item| item.trim().parse::<f32>().ok())
                        .map(|value| (value * 100.0 + 0.5) as i32)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            if parsed_components.len() != 2
                || parsed_ratios.len() != parsed_components.len()
                || parsed_components
                    .iter()
                    .any(|&component| component == 0 || component > physical.len())
            {
                continue;
            }
            let colours = [
                physical[parsed_components[0] - 1].as_str(),
                physical[parsed_components[1] - 1].as_str(),
            ];
            let colour = blend_color_multi(colours, [parsed_ratios[0], parsed_ratios[1]]);
            let Some(slot) = next_colours.get_mut(index) else {
                continue;
            };
            if slot.token().as_deref() == Some(colour.as_str()) {
                continue;
            }
            *slot = text(colour.clone());
            if let Some(multi) = next_multi.as_mut()
                && let Some(slot) = multi.get_mut(index)
            {
                *slot = text(colour);
            }
            changed = true;
        }
        if !changed {
            return Ok(());
        }
        set_values(&mut updated, "filament_colour", next_colours);
        if let Some(multi) = next_multi {
            set_values(&mut updated, "filament_multi_colour", multi);
        }
        self.refresh_slot_settings(&updated)?;
        self.documents.project_settings_raw = updated;
        Ok(())
    }

    /// `edit_mixed_filament`'s writes at the slot (`Plater.cpp:5265-5336`): the components, the ratios over the
    /// percentages' sum, the four gradient keys of a result without a gradient, each grown with defaults to reach
    /// the slot, and `blend_mixed_color` of the current colours (`:4324-4333`) where the colour keys reach it.
    pub(crate) fn apply_mixed_edit(&mut self, edit: MixedEdit) -> Result<(), SliceError> {
        let slots = self.filament_slots();
        let colour = blend_color_multi(
            edit.components
                .map(|slot| slots[slot as usize - 1].colour.as_str()),
            edit.ratios,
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
