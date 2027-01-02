use super::Project;
use super::slot_options::{set_values, text};
use crate::filament_mixer::{blend_color_multi, format_mixed_components, format_mixed_ratios};
use crate::project::raw_settings::RawConfigValue;
use crate::{SliceError, plater::MixedEdit};

impl Project {
    /// `Sidebar::update_mixed_filament_list` (`Plater.cpp:4346-4518`): a mixed slot's colour is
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
        let physical_count = is_mixed.iter().filter(|&&mixed| !mixed).count();
        let physical: Vec<String> = colours
            .iter()
            .take(physical_count)
            .filter_map(|value| value.token())
            .collect();
        let component_texts: Vec<String> = components
            .iter()
            .map(|value| value.token().unwrap_or_default())
            .collect();
        let types = &self.settings.filament.gcode.filament_type.0;
        let supports = &self.settings.filament.gcode.filament_is_support.0;
        let physical_types: Vec<String> = (0..physical_count)
            .map(|slot| {
                let raw_type = types
                    .get(slot)
                    .or_else(|| types.first())
                    .cloned()
                    .unwrap_or_default();
                let support = supports
                    .get(slot)
                    .or_else(|| supports.first())
                    .is_some_and(|value| value.0);
                let kind = match (support, raw_type.as_str()) {
                    (true, "PLA") => "PLA-S".to_owned(),
                    (true, "PA") => "PA-S".to_owned(),
                    _ => raw_type,
                };
                if kind.is_empty() {
                    "PLA".to_owned()
                } else {
                    kind
                }
            })
            .collect();
        let mismatched = crate::filament_mixer::check_mixed_filament_type_consistency(
            &is_mixed,
            &component_texts,
            &physical_types,
        );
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
            let parsed_components: Vec<usize> = component_texts
                .get(index)
                .map(|text| {
                    text.split(',')
                        .filter_map(|item| item.trim().parse::<usize>().ok())
                        .collect()
                })
                .unwrap_or_default();
            if parsed_components.len() < 2
                || parsed_components
                    .iter()
                    .any(|&component| component == 0 || component > physical_count)
                || mismatched.contains(&index)
            {
                continue;
            }
            let parsed_ratios: Vec<i32> = ratios
                .get(index)
                .and_then(RawConfigValue::token)
                .map(|text| {
                    text.split(',')
                        .filter_map(|item| item.trim().parse::<f32>().ok())
                        .map(|value| (value * 100.0 + 0.5) as i32)
                        .collect()
                })
                .unwrap_or_default();
            let weights = if parsed_ratios.len() == parsed_components.len() {
                parsed_ratios
            } else {
                let count = parsed_components.len();
                let base = 100 / count as i32;
                let mut even = vec![base; count];
                even[0] += 100 - base * count as i32;
                even
            };
            let hex_colours: Vec<&str> = parsed_components
                .iter()
                .map(|&component| {
                    physical
                        .get(component - 1)
                        .map(String::as_str)
                        .unwrap_or("#808080")
                })
                .collect();
            let colour = blend_color_multi(&hex_colours, &weights);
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
        let colours = edit
            .components
            .map(|slot| slots[slot as usize - 1].colour.as_str());
        let colour = blend_color_multi(&colours, &edit.ratios);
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
