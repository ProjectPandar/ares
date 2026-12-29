use crate::project_slice::gcode_emit::wipe_tower::estimate::config::{ConfigValue, get_at};
use crate::{DynamicPrintConfig, encode_config_value_by_key};

pub(super) fn bool_at(config: &DynamicPrintConfig, key: &str, index: usize) -> bool {
    match config.option(key) {
        ConfigValue::Bool(value) => value,
        ConfigValue::Bools(values) => get_at(&values, index),
        other => panic!("{key} is not a bool vector: {other:?}"),
    }
}

pub(super) fn int_at(config: &DynamicPrintConfig, key: &str, index: usize) -> i64 {
    match config.option(key) {
        ConfigValue::Int(value) => value,
        ConfigValue::Ints(values) => get_at(&values, index),
        other => panic!("{key} is not an int vector: {other:?}"),
    }
}

pub(super) fn float_at(config: &DynamicPrintConfig, key: &str, index: usize) -> f64 {
    match config.option(key) {
        ConfigValue::Float(value) => value,
        ConfigValue::Int(value) => value as f64,
        ConfigValue::Floats(values) => get_at(&values, index),
        ConfigValue::Ints(values) => get_at(&values, index) as f64,
        other => panic!("{key} is not a float vector: {other:?}"),
    }
}

pub(super) fn enum_at(config: &DynamicPrintConfig, key: &str) -> String {
    match config.option(key) {
        ConfigValue::Enum(value) | ConfigValue::Text(value) => value,
        other => panic!("{key} is not an enum: {other:?}"),
    }
}

pub(super) fn text_at(config: &DynamicPrintConfig, key: &str, index: usize) -> String {
    match config.option(key) {
        ConfigValue::Text(value) => value,
        ConfigValue::Strings(values) => values
            .get(index)
            .or_else(|| values.first())
            .cloned()
            .unwrap_or_default(),
        other => panic!("{key} is not a string vector: {other:?}"),
    }
}

pub(super) fn extruder_count(config: &DynamicPrintConfig) -> usize {
    match config.option("nozzle_diameter") {
        ConfigValue::Floats(values) if !values.is_empty() => values.len(),
        _ => 1,
    }
}

pub(super) fn bool_vector(config: &DynamicPrintConfig, key: &str) -> Vec<bool> {
    match config.option(key) {
        ConfigValue::Bools(values) => values,
        ConfigValue::Bool(value) => vec![value],
        other => panic!("{key} is not a bool vector: {other:?}"),
    }
}

pub(super) fn float_vector(config: &DynamicPrintConfig, key: &str) -> Vec<f64> {
    match config.option(key) {
        ConfigValue::Floats(values) => values,
        ConfigValue::Float(value) => vec![value],
        ConfigValue::Ints(values) => values.into_iter().map(|value| value as f64).collect(),
        other => panic!("{key} is not a float vector: {other:?}"),
    }
}

pub(super) fn string_vector(config: &DynamicPrintConfig, key: &str) -> Vec<String> {
    match config.option(key) {
        ConfigValue::Strings(values) => values,
        ConfigValue::Text(value) => vec![value],
        other => panic!("{key} is not a string vector: {other:?}"),
    }
}

fn encode(key: &str, value: &impl serde::Serialize) -> String {
    let json = serde_json::to_string(value).expect("config value JSON");
    encode_config_value_by_key(key, &json).expect("encode registered option")
}

pub(super) fn set_bools(config: &mut DynamicPrintConfig, key: &str, values: &[bool]) -> bool {
    set_token(config, key, &encode(key, &values))
}

pub(super) fn set_bools_token(key: &str, values: &[bool]) -> String {
    encode(key, &values)
}

pub(super) fn set_ints_token(key: &str, values: &[i64]) -> String {
    encode(key, &values)
}

pub(super) fn set_floats_token(key: &str, values: &[f64]) -> String {
    encode(key, &values)
}

pub(super) fn set_strings_token(key: &str, values: &[String]) -> String {
    encode(key, &values)
}

pub(super) fn set_float(config: &mut DynamicPrintConfig, key: &str, value: f64) -> bool {
    set_token(config, key, &encode(key, &value))
}

pub(super) fn set_floats(config: &mut DynamicPrintConfig, key: &str, values: &[f64]) -> bool {
    set_token(config, key, &encode(key, &values))
}

pub(super) fn set_strings(config: &mut DynamicPrintConfig, key: &str, values: &[String]) -> bool {
    set_token(config, key, &encode(key, &values))
}

pub(super) fn set_token(config: &mut DynamicPrintConfig, key: &str, token: &str) -> bool {
    if config.token(key) == Some(token) {
        return false;
    }
    config
        .set_deserialize_strict(key, token)
        .unwrap_or_else(|error| panic!("rule sets registered option {key}: {error}"));
    true
}

pub(super) fn final_changes(
    initial: &DynamicPrintConfig,
    config: &DynamicPrintConfig,
) -> Vec<crate::config_rules::ConfigRuleChange> {
    let mut changes = Vec::new();
    for def in crate::option_definitions() {
        let key = def.key;
        let before = initial.token(key);
        let after = config.token(key);
        if before == after {
            continue;
        }
        if before.is_some() && after.is_some() && initial.option(key) == config.option(key) {
            continue;
        }
        if let Some(value) = after {
            changes.push(crate::config_rules::ConfigRuleChange {
                key,
                value: value.to_owned(),
            });
        }
    }
    changes
}

pub(super) fn enum_at_index(config: &DynamicPrintConfig, key: &str, index: usize) -> String {
    match config.option(key) {
        ConfigValue::Enum(value) => value,
        ConfigValue::Text(value) => {
            let values: Vec<String> =
                serde_json::from_str(&value).unwrap_or_else(|_| vec![value.clone()]);
            values
                .get(index)
                .or_else(|| values.first())
                .cloned()
                .unwrap_or_default()
        }
        ConfigValue::Strings(values) => values
            .get(index)
            .or_else(|| values.first())
            .cloned()
            .unwrap_or_default(),
        other => panic!("{key} is not an enum vector: {other:?}"),
    }
}

pub(super) fn set_float_at(
    config: &mut DynamicPrintConfig,
    key: &str,
    index: usize,
    value: f64,
) -> bool {
    let mut values = float_vector(config, key);
    if index >= values.len() {
        values.resize(index + 1, 0.0);
    }
    values[index] = value;
    set_floats(config, key, &values)
}
