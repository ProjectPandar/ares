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
    Ok(embedded_raw
        .get(key)
        .and_then(|value| value.element(index).or_else(|| value.element(0)))
        .cloned()
        .or_else(|| {
            // `OrcaSlicer.cpp:3293-3301`: `CLI::run` overlays `--load-filaments`
            // onto `FullPrintConfig::defaults()`, so omitted slots retain the
            // registered option's default element rather than `null`.
            let definition = crate::options::registry::option_definition(key)?;
            let decoded = crate::options::json_deserialize::decode(
                definition.kind,
                definition.default_wire_value,
            )
            .ok()?;
            decoded.element(0).cloned()
        })
        .unwrap_or(RawConfigValue::Null))
}
