use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

pub(super) fn resize_export_nozzle_volume_types(raw: &mut ProjectSettingsRaw) {
    // OrcaSlicer.cpp:485-499,3478-3489 sizes the nozzle volume types of the project to one
    // entry per loaded nozzle before any export writes the config.
    let nozzle_count = raw.loaded_nozzle_count();
    if nozzle_count == 0 {
        return;
    }
    let types = ["nozzle_volume_type", "default_nozzle_volume_type"]
        .into_iter()
        .find_map(|key| raw.get(key).filter(|types| types.len() > 0));
    let standard = RawConfigValue::Text("Standard".to_owned());
    let values = (0..nozzle_count)
        .map(|index| {
            types
                .and_then(|types| types.element(index).or_else(|| types.element(0)))
                .unwrap_or(&standard)
                .clone()
        })
        .collect();
    raw.insert(
        "nozzle_volume_type".to_owned(),
        RawConfigValue::List(values),
    );
}
