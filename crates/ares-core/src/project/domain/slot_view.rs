use super::Project;
use crate::options::mixed_gradient::gradient_reversed;
use crate::project::raw_settings::RawConfigValue;
use crate::{FilamentSlot, FilamentSlotState, MixedSlots, mixed_gradient_ramp};

impl Project {
    /// The slots `PresetBundle::export_selections` stores (`PresetBundle.cpp:4485-4560`), with the
    /// project config's per-filament maps.
    pub(crate) fn stored_slots(&self) -> FilamentSlotState {
        let settings = self.settings();
        let gcode = &settings.project.gcode;
        let preset = &settings.project.preset;
        let print = &settings.project.print;
        FilamentSlotState {
            filaments: preset.filament_settings_id.0.clone(),
            flush_multiplier: print
                .flush_multiplier
                .0
                .iter()
                .map(|value| value.0)
                .collect(),
            flush_volumes_vector: print
                .flush_volumes_vector
                .0
                .iter()
                .map(|value| value.0)
                .collect(),
            flush_volumes_matrix: print.flush_volumes_matrix.0.clone(),
            filament_colour: settings.filament.gcode.filament_colour.0.clone(),
            filament_multi_colour: preset.filament_multi_colour.0.clone(),
            filament_colour_type: preset.filament_colour_type.0.clone(),
            filament_map: gcode.filament_map.0.iter().map(|value| value.0).collect(),
            filament_nozzle_map: gcode
                .filament_nozzle_map
                .0
                .iter()
                .map(|value| value.0)
                .collect(),
            filament_volume_map: gcode
                .filament_volume_map
                .0
                .iter()
                .map(|value| value.0)
                .collect(),
            mixed: self.mixed_slots(),
        }
    }

    fn mixed_slots(&self) -> MixedSlots {
        let slots = self.filament_slots();
        if !slots.iter().any(|slot| slot.is_mixed) {
            return MixedSlots::default();
        }
        let texts = |key: &str| -> Vec<String> {
            let stored = self.documents.project_settings_raw.get(key);
            (0..slots.len())
                .map(|index| {
                    stored
                        .and_then(|values| values.element(index))
                        .and_then(RawConfigValue::token)
                        .unwrap_or_default()
                })
                .collect()
        };
        let flags = |key: &str| {
            texts(key)
                .iter()
                .map(|flag| matches!(flag.as_str(), "1" | "true"))
                .collect()
        };
        MixedSlots {
            filament_is_mixed: flags("filament_is_mixed"),
            filament_mixed_components: texts("filament_mixed_components"),
            filament_mixed_sublayer_ratios: texts("filament_mixed_sublayer_ratios"),
            filament_mixed_gradient: flags("filament_mixed_gradient"),
            filament_mixed_gradient_range: texts("filament_mixed_gradient_range"),
            filament_mixed_gradient_curve: texts("filament_mixed_gradient_curve"),
            filament_mixed_gradient_per_part: flags("filament_mixed_gradient_per_part"),
        }
    }

    pub(crate) fn filament_slots(&self) -> Vec<FilamentSlot> {
        let settings = self.settings();
        let names = &settings.project.preset.filament_settings_id.0;
        let flags = self.documents.project_settings_raw.get("filament_is_mixed");
        let components = self
            .documents
            .project_settings_raw
            .get("filament_mixed_components");
        let ratios = self
            .documents
            .project_settings_raw
            .get("filament_mixed_sublayer_ratios");
        let gradients = self
            .documents
            .project_settings_raw
            .get("filament_mixed_gradient");
        let gradient_ranges = self
            .documents
            .project_settings_raw
            .get("filament_mixed_gradient_range");
        let gradient_curves = self
            .documents
            .project_settings_raw
            .get("filament_mixed_gradient_curve");
        let gradient_per_parts = self
            .documents
            .project_settings_raw
            .get("filament_mixed_gradient_per_part");
        settings
            .filament
            .gcode
            .filament_colour
            .0
            .iter()
            .enumerate()
            .map(|(index, colour)| {
                let flag = |flags: Option<&RawConfigValue>| {
                    flags
                        .and_then(|flags| flags.element(index))
                        .and_then(RawConfigValue::token)
                        .is_some_and(|flag| matches!(flag.as_str(), "1" | "true"))
                };
                let is_mixed = flag(flags);
                let (colours, gradient) = self.slot_colours(index, colour);
                let mixed_gradient = is_mixed && flag(gradients);
                let mixed_gradient_range = gradient_ranges
                    .filter(|_| is_mixed)
                    .and_then(|values| values.element(index))
                    .and_then(RawConfigValue::token)
                    .unwrap_or_default();
                let mixed_gradient_curve = gradient_curves
                    .filter(|_| is_mixed)
                    .and_then(|values| values.element(index))
                    .and_then(RawConfigValue::token)
                    .unwrap_or_default();
                let components = components
                    .filter(|_| is_mixed)
                    .and_then(|values| values.element(index))
                    .and_then(RawConfigValue::token)
                    .as_deref()
                    .map(parse_mixed_components)
                    .unwrap_or_default();
                let mixed_gradient_reversed =
                    mixed_gradient && gradient_reversed(&mixed_gradient_range);
                let gradient_ramp = mixed_gradient_ramp(
                    mixed_gradient,
                    &components,
                    &settings.filament.gcode.filament_colour.0,
                    &mixed_gradient_range,
                    &mixed_gradient_curve,
                );
                FilamentSlot {
                    preset: names.get(index).cloned().unwrap_or_default(),
                    colour: colour.clone(),
                    colours,
                    gradient,
                    is_mixed,
                    mixed_gradient,
                    mixed_gradient_range,
                    mixed_gradient_curve,
                    mixed_gradient_per_part: is_mixed && flag(gradient_per_parts),
                    mixed_gradient_reversed,
                    gradient_ramp,
                    components,
                    percentages: ratios
                        .filter(|_| is_mixed)
                        .and_then(|values| values.element(index))
                        .and_then(RawConfigValue::token)
                        .as_deref()
                        .map(row_percentages)
                        .unwrap_or_default(),
                }
            })
            .collect()
    }
}

fn parse_mixed_components(components: &str) -> Vec<i32> {
    components
        .split(',')
        .filter_map(|item| item.trim().parse().ok())
        .collect()
}

/// A mixed row's percentages, `(int)(v * 100 + 0.5f)` of each stored ratio (`Plater.cpp:4473-4481`).
fn row_percentages(ratios: &str) -> Vec<i32> {
    ratios
        .split(',')
        .filter_map(|item| item.trim().parse::<f32>().ok())
        .map(|ratio| (ratio * 100.0 + 0.5) as i32)
        .collect()
}
