mod aggregate;
mod basic;
mod bed_exclude_volumes;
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
pub(crate) use loaded::slot_is_mixed;

use std::collections::BTreeMap;

use crate::{SliceError, project::raw_settings::RawConfigValue};

use super::{
    SliceOptions,
    decode::decode_config_value_by_key,
    registry::{OptionValueKind, option_definition},
};

// PrintConfig.cpp:12415-12684 runs the semantic and extrusion-width checks
// before the generic range loop; every emplace keeps the first diagnostic.
pub(super) fn collect_cli_validation_errors(
    raw: &BTreeMap<String, RawConfigValue>,
    errors: &mut BTreeMap<String, String>,
) -> Result<(), SliceError> {
    let options = cli_slice_options(raw);
    merge_first(errors, options.validate_basic_fdm_options()?);
    merge_first(errors, options.validate_bed_exclude_volumes_options()?);
    merge_first(errors, options.validate_firmware_retraction_options()?);
    merge_first(errors, options.validate_gcode_flavor_option()?);
    merge_first(errors, options.validate_infill_pattern_options()?);
    merge_first(errors, options.validate_skirt_and_bridge_flow_options()?);
    merge_first(errors, options.validate_extruder_clearance_options()?);
    merge_first(errors, options.validate_filament_flow_ratio_options()?);
    merge_first(errors, options.validate_spiral_vase_cli_options()?);
    merge_first(errors, options.validate_extrusion_width_options()?);
    Ok(())
}

fn cli_slice_options(raw: &BTreeMap<String, RawConfigValue>) -> SliceOptions {
    let mut values = BTreeMap::new();
    for (key, value) in raw {
        let Some(definition) = option_definition(key) else {
            continue;
        };
        let value = match definition.kind {
            OptionValueKind::String => match value {
                RawConfigValue::Text(text) => serde_json::Value::String(text.clone()),
                _ => continue,
            },
            OptionValueKind::Strings => match value {
                RawConfigValue::Text(text) => {
                    serde_json::Value::Array(vec![serde_json::Value::String(text.clone())])
                }
                RawConfigValue::List(items) => {
                    let Some(strings) = items
                        .iter()
                        .map(|item| match item {
                            RawConfigValue::Text(text) => {
                                Some(serde_json::Value::String(text.clone()))
                            }
                            _ => None,
                        })
                        .collect::<Option<Vec<_>>>()
                    else {
                        continue;
                    };
                    serde_json::Value::Array(strings)
                }
                _ => continue,
            },
            OptionValueKind::FloatOrPercent => {
                let Some(serialized) = raw_serialized(definition.kind, value) else {
                    continue;
                };
                serde_json::Value::String(serialized)
            }
            kind => {
                let Some(serialized) = raw_serialized(kind, value) else {
                    continue;
                };
                let Ok(decoded) = decode_config_value_by_key(key, &serialized) else {
                    continue;
                };
                let Ok(value) = serde_json::from_str(&decoded) else {
                    continue;
                };
                value
            }
        };
        values.insert(key.clone(), value);
    }
    SliceOptions { values }
}

fn raw_serialized(kind: OptionValueKind, value: &RawConfigValue) -> Option<String> {
    match value {
        RawConfigValue::Text(text) => Some(text.clone()),
        RawConfigValue::List(items) if kind == OptionValueKind::PointsGroups => items
            .iter()
            .map(|group| match group {
                RawConfigValue::Text(text) => Some(text.clone()),
                RawConfigValue::List(points) => points
                    .iter()
                    .map(|point| match point {
                        RawConfigValue::Text(text) => Some(text.as_str()),
                        _ => None,
                    })
                    .collect::<Option<Vec<_>>>()
                    .map(|points| points.join(",")),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()
            .map(|groups| groups.join("#")),
        RawConfigValue::List(items) => items
            .iter()
            .map(|item| match item {
                RawConfigValue::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()
            .map(|items| items.join(",")),
        _ => None,
    }
}

fn merge_first(target: &mut BTreeMap<String, String>, source: BTreeMap<String, String>) {
    for (key, message) in source {
        target.entry(key).or_insert(message);
    }
}

pub(super) fn collect_cli_mixed_errors(
    raw: &BTreeMap<String, RawConfigValue>,
    errors: &mut BTreeMap<String, String>,
) {
    for (key, message) in loaded::cli_validation_errors(raw) {
        errors.entry(key).or_insert(message);
    }
}

#[cfg(test)]
mod tests;
