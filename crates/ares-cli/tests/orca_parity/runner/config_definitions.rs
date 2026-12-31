use std::collections::BTreeMap;
use std::process::Command;

use serde_json::Value;

#[path = "config_definitions/defaults.rs"]
mod defaults;

use defaults::defaults_match;

fn base_type(code: i64) -> &'static str {
    match code {
        1 => "float",
        16385 => "floats",
        2 => "int",
        16386 => "ints",
        3 => "string",
        16387 => "strings",
        4 => "percent",
        16388 => "percents",
        5 => "float_or_percent",
        16389 => "floats_or_percents",
        6 => "point",
        16390 => "points",
        7 => "point3",
        8 => "bool",
        16392 => "bools",
        9 => "enum",
        16393 => "enums",
        16394 => "points_groups",
        16395 => "ints_groups",
        other => Box::leak(format!("type_{other}").into_boxed_str()),
    }
}

fn mode_name(code: i64) -> &'static str {
    match code {
        0 => "simple",
        1 => "advanced",
        2 => "expert",
        3 => "develop",
        other => Box::leak(format!("mode_{other}").into_boxed_str()),
    }
}

fn gui_type_name(code: i64) -> &'static str {
    match code {
        0 => "undefined",
        1 => "i_enum_open",
        2 => "f_enum_open",
        3 => "color",
        4 => "select_open",
        5 => "slider",
        6 => "legend",
        7 => "one_string",
        8 => "plugin_picker",
        9 => "plugin_config",
        10 => "printer_agent_select",
        other => Box::leak(format!("gui_type_{other}").into_boxed_str()),
    }
}

fn printer_technology_name(code: i64) -> &'static str {
    match code {
        0 => "fff",
        1 => "sla",
        2 => "unknown",
        3 => "any",
        other => Box::leak(format!("technology_{other}").into_boxed_str()),
    }
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn optional_text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn string_array(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|item| item.as_str().unwrap_or_default().to_owned())
                .collect()
        })
        .unwrap_or_default()
}

fn record(
    diffs: &mut Vec<String>,
    key: &str,
    field: &str,
    original: impl std::fmt::Display,
    ares: impl std::fmt::Display,
) {
    diffs.push(format!("{key}.{field}: original={original} ares={ares}"));
}

fn record_value(diffs: &mut Vec<String>, key: &str, field: &str, original: &Value, ares: &Value) {
    record(
        diffs,
        key,
        field,
        serde_json::to_string(original).unwrap_or_default(),
        serde_json::to_string(ares).unwrap_or_default(),
    );
}

fn float_field(
    diffs: &mut Vec<String>,
    key: &str,
    field: &str,
    original: Option<f64>,
    ares: &Value,
) {
    match (original, ares.as_f64()) {
        (None, None) => (),
        (Some(original), Some(value)) if (original as f32) == (value as f32) => (),
        (Some(original), Some(value)) => record(diffs, key, field, original, value),
        (Some(original), None) => record(diffs, key, field, original, "null"),
        (None, Some(value)) => record(diffs, key, field, "null", value),
    }
}

fn int_field(diffs: &mut Vec<String>, key: &str, field: &str, original: Option<i64>, ares: &Value) {
    let value = ares.as_i64().or_else(|| {
        ares.as_f64()
            .filter(|number| number.fract() == 0.0)
            .map(|number| number as i64)
    });
    match (original, value) {
        (None, None) => (),
        (Some(original), Some(value)) if original == value => (),
        (Some(original), Some(value)) => record(diffs, key, field, original, value),
        (Some(original), None) => record(diffs, key, field, original, "null"),
        (None, Some(value)) => record(diffs, key, field, "null", value),
    }
}

fn enum_keys_map(value: &Value) -> BTreeMap<String, i64> {
    value
        .as_object()
        .map(|map| {
            map.iter()
                .filter_map(|(key, code)| code.as_i64().map(|code| (key.clone(), code)))
                .collect()
        })
        .unwrap_or_default()
}

fn compare_definition(probe: &Value, ares: &Value, diffs: &mut Vec<String>) {
    let key = text(&probe["key"]);
    let original_type = probe["type"].as_i64().unwrap_or(0);
    let original_base = base_type(original_type);
    let ares_type = text(&ares["type"]);
    let ares_base = ares_type.strip_suffix("_nullable").unwrap_or(&ares_type);
    if original_base != ares_base {
        record(diffs, &key, "type", original_base, &ares_type);
    }
    if probe["nullable"].as_bool() != ares["nullable"].as_bool() {
        record(
            diffs,
            &key,
            "nullable",
            &probe["nullable"],
            &ares["nullable"],
        );
    }
    let original_default = text(&probe["default"]);
    let ares_default = text(&ares["default_value"]);
    if !defaults_match(original_type, &original_default, &ares_default) {
        record(diffs, &key, "default", &original_default, &ares_default);
    }
    for field in [
        "label",
        "full_label",
        "category",
        "tooltip",
        "sidetext",
        "ratio_over",
        "gui_flags",
    ] {
        let original = optional_text(&probe[field]);
        let other = optional_text(&ares[field]);
        if original != other {
            record(diffs, &key, field, &original, &other);
        }
    }
    for field in ["enum_values", "enum_labels"] {
        let original = string_array(&probe[field]);
        let other = string_array(&ares[field]);
        if original != other {
            record_value(diffs, &key, field, &probe[field], &ares[field]);
        }
    }
    let probe_map = enum_keys_map(&probe["enum_keys_map"]);
    let original_values = string_array(&probe["enum_values"]);
    let original_keys: BTreeMap<String, i64> = original_values
        .iter()
        .filter_map(|value| probe_map.get(value).map(|code| (value.clone(), *code)))
        .collect();
    let values = string_array(&ares["enum_values"]);
    let codes = ares["enum_keys"].as_array().cloned().unwrap_or_default();
    let ares_keys: BTreeMap<String, i64> = values
        .iter()
        .zip(codes.iter())
        .filter_map(|(value, code)| {
            code.as_i64()
                .filter(|code| *code >= 0)
                .map(|code| (value.clone(), code))
        })
        .collect();
    if original_keys != ares_keys {
        record(
            diffs,
            &key,
            "enum_keys_map",
            format!("{original_keys:?}"),
            format!("{ares_keys:?}"),
        );
    }
    let min_default = -(f32::MAX as f64);
    let max_default = f32::MAX as f64;
    let min = probe["min"].as_f64().unwrap_or(min_default);
    let max = probe["max"].as_f64().unwrap_or(max_default);
    let max_literal = probe["max_literal"].as_f64().unwrap_or(1.0);
    float_field(
        diffs,
        &key,
        "min",
        (min != min_default).then_some(min),
        &ares["min"],
    );
    float_field(
        diffs,
        &key,
        "max",
        (max != max_default).then_some(max),
        &ares["max"],
    );
    float_field(
        diffs,
        &key,
        "max_literal",
        (max_literal != 1.0).then_some(max_literal),
        &ares["max_literal"],
    );
    let original_mode = mode_name(probe["mode"].as_i64().unwrap_or(0));
    let ares_mode = text(&ares["mode"]);
    if original_mode != ares_mode {
        record(diffs, &key, "mode", original_mode, &ares_mode);
    }
    let original_gui = gui_type_name(probe["gui_type"].as_i64().unwrap_or(0));
    let ares_gui = text(&ares["gui_type"]);
    if original_gui != ares_gui {
        record(diffs, &key, "gui_type", original_gui, &ares_gui);
    }
    for field in ["multiline", "full_width", "is_code", "readonly"] {
        if probe[field].as_bool() != ares[field].as_bool() {
            record(diffs, &key, field, &probe[field], &ares[field]);
        }
    }
    let height = probe["height"].as_i64().unwrap_or(-1);
    let width = probe["width"].as_i64().unwrap_or(-1);
    int_field(
        diffs,
        &key,
        "height",
        (height != -1).then_some(height),
        &ares["height"],
    );
    int_field(
        diffs,
        &key,
        "width",
        (width != -1).then_some(width),
        &ares["width"],
    );
    for field in ["aliases", "shortcut"] {
        if string_array(&probe[field]) != string_array(&ares[field]) {
            record_value(diffs, &key, field, &probe[field], &ares[field]);
        }
    }
    let original_technology =
        printer_technology_name(probe["printer_technology"].as_i64().unwrap_or(2));
    let ares_technology = text(&ares["printer_technology"]);
    if original_technology != ares_technology {
        record(
            diffs,
            &key,
            "printer_technology",
            original_technology,
            &ares_technology,
        );
    }
}

fn compare_metadata(probe: &Value, metadata: &ares_core::OptionMetadata, diffs: &mut Vec<String>) {
    let key = text(&probe["key"]);
    let min_default = -(f32::MAX as f64);
    let max_default = f32::MAX as f64;
    let original_min = probe["min"].as_f64().unwrap_or(min_default);
    let expected_min = (original_min != min_default).then_some(original_min as f32);
    if metadata.min.map(|v| v as f32) != expected_min {
        record(
            diffs,
            &key,
            "metadata.min",
            format!("{expected_min:?}"),
            format!("{:?}", metadata.min),
        );
    }
    let original_max = probe["max"].as_f64().unwrap_or(max_default);
    let expected_max = (original_max != max_default).then_some(original_max as f32);
    if metadata.max.map(|v| v as f32) != expected_max {
        record(
            diffs,
            &key,
            "metadata.max",
            format!("{expected_max:?}"),
            format!("{:?}", metadata.max),
        );
    }
    if metadata.nullable != probe["nullable"].as_bool().unwrap_or(false) {
        record(
            diffs,
            &key,
            "metadata.nullable",
            &probe["nullable"],
            metadata.nullable,
        );
    }
    let original_enums: Vec<&str> = probe["enum_values"]
        .as_array()
        .map(|items| items.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if metadata.enum_values != original_enums.as_slice() {
        record(
            diffs,
            &key,
            "metadata.enum_values",
            format!("{original_enums:?}"),
            format!("{:?}", metadata.enum_values),
        );
    }
}

#[test]
fn compiled_config_definitions_match_ares() {
    let Some(probe) = crate::native_environment::binary("ARES_CONFIG_DEF_BIN") else {
        return;
    };
    let output = Command::new(&probe).output().expect("run config-def probe");
    assert!(
        output.status.success(),
        "config-def probe failed: {:?}",
        output
    );
    let rows: Vec<Value> = String::from_utf8(output.stdout)
        .expect("config-def probe UTF-8")
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).expect("config-def JSON row"))
        .collect();
    let ares_json: Value =
        serde_json::from_slice(ares_core::print_config_def_json()).expect("Ares JSON");
    let ares_rows = ares_json["options"].as_array().expect("Ares options array");
    let ares_by_key: BTreeMap<String, &Value> = ares_rows
        .iter()
        .map(|row| (text(&row["key"]), row))
        .collect();
    let metadata_by_key: BTreeMap<&str, &ares_core::OptionMetadata> =
        ares_core::option_metadata_table()
            .iter()
            .map(|entry| (entry.key, entry))
            .collect();
    let probe_by_key: BTreeMap<String, &Value> =
        rows.iter().map(|row| (text(&row["key"]), row)).collect();
    let mut diffs = Vec::new();
    for key in probe_by_key.keys() {
        let Some(ares) = ares_by_key.get(key) else {
            record(&mut diffs, key, "key", "present", "missing");
            continue;
        };
        compare_definition(probe_by_key[key], ares, &mut diffs);
        match metadata_by_key.get(key.as_str()) {
            Some(metadata) => compare_metadata(probe_by_key[key], metadata, &mut diffs),
            None => record(&mut diffs, key, "metadata.key", "present", "missing"),
        }
    }
    for key in ares_by_key
        .keys()
        .filter(|key| !probe_by_key.contains_key(*key))
    {
        record(&mut diffs, key, "key", "missing", "present");
    }
    for key in metadata_by_key
        .keys()
        .filter(|key| !probe_by_key.contains_key(**key))
    {
        record(&mut diffs, key, "metadata.key", "missing", "present");
    }
    assert!(
        diffs.is_empty(),
        "{} config definition differences:\n{}",
        diffs.len(),
        diffs.join("\n")
    );
}
