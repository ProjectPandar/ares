use ares_core::config_rules::FilamentRuleFacts;
use serde_json::{Value, json};

pub(super) fn fields(
    filaments: &[FilamentRuleFacts],
) -> (Vec<String>, serde_json::Map<String, Value>) {
    let presets = filaments
        .iter()
        .enumerate()
        .map(|(index, _)| format!("f{index}"))
        .collect();
    let configs = filaments
        .iter()
        .enumerate()
        .map(|(index, filament)| {
            (
                format!("f{index}"),
                json!({
                    "filament_type": filament.filament_type,
                    "filament_soluble": filament.filament_soluble,
                    "filament_is_support": filament.filament_is_support,
                }),
            )
        })
        .collect();
    (presets, configs)
}
