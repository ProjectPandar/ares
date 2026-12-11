use super::Project;
use crate::FilamentSlot;
use crate::project::raw_settings::RawConfigValue;

impl Project {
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
                FilamentSlot {
                    preset: names.get(index).cloned().unwrap_or_default(),
                    colour: colour.clone(),
                    colours,
                    gradient,
                    is_mixed,
                    mixed_gradient: is_mixed && flag(gradients),
                    components: components
                        .filter(|_| is_mixed)
                        .and_then(|values| values.element(index))
                        .and_then(RawConfigValue::token)
                        .as_deref()
                        .map(parse_mixed_components)
                        .unwrap_or_default(),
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
