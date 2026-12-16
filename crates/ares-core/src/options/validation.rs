mod aggregate;
mod basic;
mod dimensions;
mod dispatch;
mod extrusion_width;
mod firmware_retraction;
mod flow;
mod gcode_flavor;
mod helpers;
mod infill_pattern;
pub(in crate::options) mod loaded;
mod spiral_vase;

use std::collections::BTreeMap;

use crate::{SliceError, project::raw_settings::RawConfigValue};

use super::{
    SliceOptions,
    decode::decode_config_value_by_key,
    registry::{OptionValueKind, option_definition},
};

// PrintConfig.cpp:12493–12516 checks the domains of these parsed enums.
pub(super) fn collect_cli_enum_errors(
    raw: &BTreeMap<String, RawConfigValue>,
    errors: &mut BTreeMap<String, String>,
) -> Result<(), SliceError> {
    let options = SliceOptions {
        values: raw
            .iter()
            .filter_map(|(key, value)| {
                let (RawConfigValue::Text(token), OptionValueKind::Enum) =
                    (value, option_definition(key)?.kind)
                else {
                    return None;
                };
                Some((key.clone(), serde_json::Value::String(token.clone())))
            })
            .collect(),
    };
    errors.extend(options.validate_gcode_flavor_option()?);
    errors.extend(options.validate_infill_pattern_options()?);
    Ok(())
}

pub(super) fn collect_cli_mixed_errors(
    raw: &BTreeMap<String, RawConfigValue>,
    errors: &mut BTreeMap<String, String>,
) {
    for (key, message) in loaded::cli_validation_errors(raw) {
        errors.entry(key).or_insert(message);
    }
}

const SPIRAL_VASE_KEYS: &[&str] = &[
    "spiral_mode",
    "wall_loops",
    "sparse_infill_density",
    "top_shell_layers",
    "enable_support",
    "enforce_support_layers",
];

// PrintConfig.cpp:12554-12582 checks the cross-key spiral vase
// companions over the CLI values plus print-config defaults.
pub(super) fn collect_cli_spiral_errors(
    raw: &BTreeMap<String, RawConfigValue>,
    errors: &mut BTreeMap<String, String>,
) -> Result<(), SliceError> {
    let mut values = BTreeMap::new();
    for key in SPIRAL_VASE_KEYS {
        let Some(RawConfigValue::Text(token)) = raw.get(*key) else {
            continue;
        };
        let decoded = decode_config_value_by_key(key, token)
            .map_err(|reason| SliceError::InvalidInput(format!("{key}: {reason}")))?;
        let value: serde_json::Value = serde_json::from_str(&decoded)
            .map_err(|error| SliceError::InvalidInput(format!("{key}: {error}")))?;
        values.insert((*key).to_owned(), value);
    }
    let options = SliceOptions { values };
    for (key, message) in options.validate_spiral_vase_cli_options()? {
        errors.entry(key).or_insert(message);
    }
    Ok(())
}
