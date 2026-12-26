use crate::{
    SliceError,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

use super::{FilamentSlots, variant::try_default_value};

/// Keys upstream skips at the per-filament merge (`OrcaSlicer.cpp:3738-3739`);
/// their emptiness is legal — the compatibility gate treats an empty
/// `compatible_printers` as unrestricted, so they never reach `set_at`.
const SKIPPED_BY_SET_AT: [&str; 5] = [
    "compatible_printers",
    "compatible_prints",
    "model_id",
    "dev_model_name",
    "filament_settings_id",
];

/// Overlays a non-variant filament vector option sequentially across loaded
/// slots (`OrcaSlicer.cpp:3738-3773`, `Config.hpp:451-472` `set_at`).
pub(super) fn overlay_non_variant_filament_vector(
    embedded_raw: &ProjectSettingsRaw,
    filament_raws: &[ProjectSettingsRaw],
    slots: FilamentSlots<'_>,
    key: &str,
) -> Result<Option<Vec<RawConfigValue>>, SliceError> {
    if SKIPPED_BY_SET_AT.contains(&key) {
        return Ok(None);
    }

    // `OrcaSlicer.cpp:3743`: `m_print_config.option(opt_key, true)` starts from
    // the embedded vector when present, or a 1-element vector initialized from
    // `FullPrintConfig::defaults()` when absent.
    let mut values = match embedded_raw.get(key) {
        Some(RawConfigValue::List(existing)) => existing.clone(),
        Some(scalar) => vec![scalar.clone()],
        None => try_default_value(key)
            .map(|value| vec![value])
            .unwrap_or_default(),
    };

    for (source, raw) in filament_raws.iter().enumerate() {
        let Some(value) = raw.get(key) else {
            continue;
        };
        // `set_at(src, index - 1, 0)` throws when the source vector is empty
        // (`Config.hpp:465-466`); upstream aborts on the uncaught exception
        // while Ares returns the same message as `InvalidInput` (see O8 ARD).
        if matches!(value, RawConfigValue::List(items) if items.is_empty()) {
            return Err(SliceError::InvalidInput(
                "ConfigOptionVector::set_at(): Assigning from an empty vector".to_owned(),
            ));
        }
        let Some(element) = value.element(0) else {
            continue;
        };
        let target = slots.target(source);
        if values.len() <= target {
            // `Config.hpp:455-459`: growth pads new slots with `values.front()`.
            let pad = values
                .first()
                .cloned()
                .or_else(|| try_default_value(key))
                .unwrap_or(RawConfigValue::Null);
            values.resize(target + 1, pad);
        }
        values[target] = element.clone();
    }

    Ok(Some(values))
}
