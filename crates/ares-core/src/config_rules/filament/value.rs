use crate::project_slice::gcode_emit::wipe_tower::estimate::config::{ConfigValue, get_at};
use crate::{DynamicPrintConfig, OptionValueKind, encode_config_value_by_key, option_definition};

pub(super) fn variant_index(facts: &crate::config_rules::ConfigRuleFacts) -> usize {
    facts.variant_index.max(0) as usize
}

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

fn is_nullable_vector(kind: OptionValueKind) -> bool {
    matches!(
        kind,
        OptionValueKind::BoolsNullable
            | OptionValueKind::IntsNullable
            | OptionValueKind::FloatsNullable
            | OptionValueKind::PercentsNullable
            | OptionValueKind::EnumsNullable
            | OptionValueKind::FloatsOrPercents
    )
}

/// `ConfigOptionVectorBase::is_nil(index)`; reads the serialized `nil` marker so nullable
/// bool/int/enum vectors keep nil distinct from false/0.
pub(super) fn is_nil_at(config: &DynamicPrintConfig, key: &str, index: usize) -> bool {
    let kind = option_definition(key).expect("registered option").kind;
    if !is_nullable_vector(kind) {
        return false;
    }
    let token = config.token(key).unwrap_or("");
    if token.is_empty() {
        return true;
    }
    let mut elements = token.split(',');
    let element = elements
        .nth(index)
        .or_else(|| token.split(',').next())
        .unwrap_or("");
    element.trim() == "nil"
}

pub(super) fn float_vector(config: &DynamicPrintConfig, key: &str) -> Vec<Option<f64>> {
    match config.option(key) {
        ConfigValue::Floats(values) => values
            .into_iter()
            .map(|value| (!value.is_nan()).then_some(value))
            .collect(),
        ConfigValue::Ints(values) => values.into_iter().map(|value| Some(value as f64)).collect(),
        other => panic!("{key} is not a float vector: {other:?}"),
    }
}

pub(super) fn encode_nullable_floats(key: &str, values: &[Option<f64>]) -> String {
    let json = serde_json::to_string(values).expect("float vector JSON");
    encode_config_value_by_key(key, &json).expect("encode registered float vector")
}

pub(super) fn encode_ints(key: &str, values: &[i64]) -> String {
    let json = serde_json::to_string(values).expect("int vector JSON");
    encode_config_value_by_key(key, &json).expect("encode registered int vector")
}

pub(super) fn encode_floats(key: &str, values: &[f64]) -> String {
    let json = serde_json::to_string(values).expect("float vector JSON");
    encode_config_value_by_key(key, &json).expect("encode registered float vector")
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

pub(super) fn set_float_at(
    config: &mut DynamicPrintConfig,
    key: &str,
    index: usize,
    value: Option<f64>,
) -> bool {
    let mut values = float_vector(config, key);
    if index >= values.len() {
        values.resize(index + 1, None);
    }
    values[index] = value;
    let token = encode_nullable_floats(key, &values);
    set_token(config, key, &token)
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
        if before != after
            && let Some(value) = after
        {
            changes.push(crate::config_rules::ConfigRuleChange {
                key,
                value: value.to_owned(),
            });
        }
    }
    changes
}
