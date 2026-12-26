use crate::{
    SliceError,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

/// Keys upstream skips at the per-filament merge (`OrcaSlicer.cpp:3293`);
/// their emptiness is legal — the compatibility gate treats an empty
/// `compatible_printers` as unrestricted, so they never reach `set_at`.
const SKIPPED_BY_SET_AT: [&str; 5] = [
    "compatible_printers",
    "compatible_prints",
    "model_id",
    "dev_model_name",
    "filament_settings_id",
];

/// One slot of a non-variant filament-vector overlay (`OrcaSlicer.cpp:3293–3301` `set_at`).
pub(super) fn filament_slot(
    embedded_raw: &ProjectSettingsRaw,
    loaded: Option<&ProjectSettingsRaw>,
    key: &str,
    index: usize,
) -> Result<RawConfigValue, SliceError> {
    if let Some(value) = loaded.and_then(|raw| raw.get(key)) {
        // `set_at(src, index - 1, 0)` throws when the source vector is
        // empty (`Config.hpp:432-441`); upstream aborts on the uncaught
        // exception while Ares returns the same message as `InvalidInput`
        // (accepted deviation, see the O8 ARD).
        if matches!(value, RawConfigValue::List(values) if values.is_empty())
            && !SKIPPED_BY_SET_AT.contains(&key)
        {
            return Err(SliceError::InvalidInput(
                "ConfigOptionVector::set_at(): Assigning from an empty vector".to_owned(),
            ));
        }
        if let Some(element) = value.element(0) {
            return Ok(element.clone());
        }
    }
    if let Some(value) = embedded_raw.get(key) {
        return Ok(value
            .element(index)
            .or_else(|| value.element(0))
            .cloned()
            .unwrap_or(RawConfigValue::Null));
    }
    // `OrcaSlicer.cpp:3293-3301,3742,3769` + `Config.hpp:451-469`: an absent
    // non-variant filament vector key is materialized from `PrintConfigDef`
    // defaults before `set_at` front-copy growth fills unloaded slots.
    Ok(crate::profiles::filament_definition_default_value(key)?
        .and_then(|value| value.element(index).or_else(|| value.element(0)).cloned())
        .unwrap_or(RawConfigValue::Null))
}
