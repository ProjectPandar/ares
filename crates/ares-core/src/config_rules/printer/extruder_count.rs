use std::collections::BTreeMap;

use serde_json::Value;

use crate::{
    DynamicPrintConfig, SliceOptions, decode_config_value_by_key, encode_config_value_by_key,
    extruder_option_keys, printer_options_with_variant_2,
};

fn load_option(config: &DynamicPrintConfig, key: &str, values: &mut BTreeMap<String, Value>) {
    let Some(token) = config.token(key) else {
        return;
    };
    let typed = decode_config_value_by_key(key, token)
        .unwrap_or_else(|error| panic!("decode printer option {key}: {error}"));
    let value = serde_json::from_str(&typed)
        .unwrap_or_else(|error| panic!("parse printer option {key}: {error}"));
    values.insert(key.to_owned(), value);
}

/// `DynamicPrintConfig::set_num_extruders` (`PrintConfig.cpp:10629-10690`) through the
/// core `SliceOptions::set_num_extruders` port.
pub(super) fn set_num_extruders(config: &mut DynamicPrintConfig, count: usize) -> bool {
    let mut values = BTreeMap::new();
    for key in [
        "extruder_variant_list",
        "printer_extruder_id",
        "printer_extruder_variant",
    ] {
        load_option(config, key, &mut values);
    }
    for key in printer_options_with_variant_2() {
        load_option(config, key, &mut values);
    }
    for key in extruder_option_keys() {
        if *key != "default_filament_profile" {
            load_option(config, key, &mut values);
        }
    }
    let mut options = SliceOptions::from_values(values);
    options
        .set_num_extruders(count)
        .unwrap_or_else(|error| panic!("resize printer extruders to {count}: {error}"));
    let mut changed = false;
    for (key, value) in options.values() {
        let token = encode_config_value_by_key(key, &value.to_string())
            .unwrap_or_else(|error| panic!("encode printer option {key}: {error}"));
        if config.token(key) == Some(token.as_str()) {
            continue;
        }
        config
            .set_deserialize_strict(key, &token)
            .unwrap_or_else(|error| panic!("write printer option {key}: {error}"));
        changed = true;
    }
    changed
}
