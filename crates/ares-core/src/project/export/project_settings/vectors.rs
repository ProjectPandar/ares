use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

pub(super) fn resize_cli_export_vectors(raw: &mut ProjectSettingsRaw) {
    // OrcaSlicer.cpp:3975-3985 grows the per-filament vectors to the palette.
    let filament_count = raw.get("filament_colour").map_or(0, RawConfigValue::len);
    for (key, fallback, follows_first) in [
        ("filament_diameter", "1.75", true),
        ("filament_is_support", "0", false),
    ] {
        if filament_count == 0 {
            break;
        }
        let placeholder = RawConfigValue::Text(fallback.to_owned());
        let existing = raw.get(key).cloned().unwrap_or_else(|| placeholder.clone());
        if existing.len() >= filament_count {
            continue;
        }
        let fill = if follows_first {
            existing.element(0).cloned().unwrap_or(placeholder)
        } else {
            placeholder
        };
        let values = (0..filament_count)
            .map(|index| {
                existing
                    .element(index)
                    .cloned()
                    .unwrap_or_else(|| fill.clone())
            })
            .collect();
        raw.insert(key.to_owned(), RawConfigValue::List(values));
    }
    // OrcaSlicer.cpp:3415-3441 sizes the project's nozzle volume types to one
    // entry per nozzle before any export writes the config.
    let nozzle_count = raw.get("nozzle_diameter").map_or(0, RawConfigValue::len);
    if nozzle_count == 0 {
        return;
    }
    let existing = raw.get("nozzle_volume_type").cloned();
    let fallback = raw.get("default_nozzle_volume_type").cloned();
    let first = existing
        .as_ref()
        .and_then(|value| value.element(0))
        .or_else(|| fallback.as_ref().and_then(|value| value.element(0)))
        .cloned()
        .unwrap_or_else(|| RawConfigValue::Text("Standard".to_owned()));
    let values = (0..nozzle_count)
        .map(|index| {
            existing
                .as_ref()
                .and_then(|value| value.element(index))
                .or_else(|| fallback.as_ref().and_then(|value| value.element(index)))
                .cloned()
                .unwrap_or_else(|| first.clone())
        })
        .collect();
    raw.insert(
        "nozzle_volume_type".to_owned(),
        RawConfigValue::List(values),
    );
}
