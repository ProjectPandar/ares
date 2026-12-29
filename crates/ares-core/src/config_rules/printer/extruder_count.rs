use crate::config_rules::printer::value;
use crate::project_slice::gcode_emit::wipe_tower::estimate::config::ConfigValue;
use crate::{DynamicPrintConfig, encode_config_value_by_key};
use serde_json::Value;

fn resize_values<T: Clone>(mut values: Vec<T>, target: usize, default: T) -> Vec<T> {
    if target < values.len() {
        values.truncate(target);
    } else if target > values.len() {
        let fill = values.first().cloned().unwrap_or(default);
        values.resize(target, fill);
    }
    values
}

fn default_first(default: &ConfigValue) -> ConfigValue {
    match default {
        ConfigValue::Floats(values) => {
            ConfigValue::Floats(values.first().copied().into_iter().collect())
        }
        ConfigValue::Ints(values) => {
            ConfigValue::Ints(values.first().copied().into_iter().collect())
        }
        ConfigValue::Bools(values) => {
            ConfigValue::Bools(values.first().copied().into_iter().collect())
        }
        ConfigValue::Strings(values) => {
            ConfigValue::Strings(values.first().cloned().into_iter().collect())
        }
        ConfigValue::Text(json) => {
            let first = serde_json::from_str::<Vec<Value>>(json)
                .ok()
                .and_then(|values| values.into_iter().next())
                .unwrap_or(Value::Null);
            ConfigValue::Text(Value::Array(vec![first]).to_string())
        }
        other => other.clone(),
    }
}

fn resize_option(
    config: &mut DynamicPrintConfig,
    key: &str,
    target: usize,
    default: &ConfigValue,
) -> bool {
    let before = config.token(key).unwrap_or("").to_owned();
    let current = config.option(key);
    let fallback = default_first(default);
    let token = match (current, fallback) {
        (ConfigValue::Floats(values), ConfigValue::Floats(defaults)) => {
            let resized = resize_values(values, target, defaults.first().copied().unwrap_or(0.0));
            crate::config_rules::printer::value::set_floats_token(key, &resized)
        }
        (ConfigValue::Ints(values), ConfigValue::Ints(defaults)) => {
            let resized = resize_values(values, target, defaults.first().copied().unwrap_or(0));
            crate::config_rules::printer::value::set_ints_token(key, &resized)
        }
        (ConfigValue::Bools(values), ConfigValue::Bools(defaults)) => {
            let resized = resize_values(values, target, defaults.first().copied().unwrap_or(false));
            crate::config_rules::printer::value::set_bools_token(key, &resized)
        }
        (ConfigValue::Strings(values), ConfigValue::Strings(defaults)) => {
            let resized = resize_values(
                values,
                target,
                defaults.first().cloned().unwrap_or_default(),
            );
            crate::config_rules::printer::value::set_strings_token(key, &resized)
        }
        (ConfigValue::Text(json), ConfigValue::Text(default_json)) => {
            let mut values: Vec<Value> = serde_json::from_str(&json).unwrap_or_default();
            let default_value = serde_json::from_str::<Vec<Value>>(&default_json)
                .ok()
                .and_then(|values| values.into_iter().next())
                .unwrap_or(Value::Null);
            values = resize_values(values, target, default_value);
            encode_config_value_by_key(key, &Value::Array(values).to_string())
                .unwrap_or_else(|error| panic!("resize {key}: {error}"))
        }
        (current, _) => {
            panic!("extruder option {key} is not a vector: {current:?}")
        }
    };
    if before == token {
        return false;
    }
    config
        .set_deserialize_strict(key, &token)
        .unwrap_or_else(|error| panic!("resize registered option {key}: {error}"));
    true
}

pub(super) fn set_num_extruders(config: &mut DynamicPrintConfig, count: usize) -> bool {
    let defaults = DynamicPrintConfig::full_print_config();
    let mut changed = false;
    let variants = resize_values(
        value::string_vector(config, "extruder_variant_list"),
        count,
        "Direct Drive Standard".to_owned(),
    );
    changed |= resize_option(
        config,
        "extruder_variant_list",
        variants.len(),
        &defaults.option("extruder_variant_list"),
    );
    let variants = value::string_vector(config, "extruder_variant_list");
    let mut ids = Vec::new();
    let mut names = Vec::new();
    for (index, group) in variants.iter().enumerate() {
        for token in group.split(',') {
            let token = token.trim();
            if token.is_empty() {
                continue;
            }
            ids.push(index as i64 + 1);
            names.push(token.to_owned());
        }
    }
    changed |= resize_option(
        config,
        "printer_extruder_id",
        ids.len(),
        &defaults.option("printer_extruder_id"),
    );
    // The id list is rebuilt from the variant groups; keep its generated values.
    let id_token = value::set_ints_token("printer_extruder_id", &ids);
    if config.token("printer_extruder_id") != Some(id_token.as_str()) {
        config
            .set_deserialize_strict("printer_extruder_id", &id_token)
            .expect("resize printer_extruder_id");
        changed = true;
    }
    let variant_token = value::set_strings_token("printer_extruder_variant", &names);
    if config.token("printer_extruder_variant") != Some(variant_token.as_str()) {
        config
            .set_deserialize_strict("printer_extruder_variant", &variant_token)
            .expect("resize printer_extruder_variant");
        changed = true;
    }
    let machine_len = names.len();
    for key in crate::printer_options_with_variant_2() {
        changed |= resize_option(config, key, machine_len * 2, &defaults.option(key));
    }
    for key in crate::extruder_option_keys() {
        if *key == "default_filament_profile" {
            continue;
        }
        let target = if crate::printer_options_with_variant_1().contains(key) {
            machine_len
        } else if crate::printer_options_with_variant_2().contains(key) {
            machine_len * 2
        } else {
            count
        };
        changed |= resize_option(config, key, target, &defaults.option(key));
    }
    changed
}
