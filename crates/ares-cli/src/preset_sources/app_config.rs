//! `AppConfig.cpp:805-1000` validation for the CLI preset folder.

use std::{fs, path::Path};

use serde_json::Value;

pub(super) fn preset_folder(datadir: &Path) -> Result<String, Box<dyn std::error::Error>> {
    let path = datadir.join("OrcaSlicer.conf");
    if !path.is_file() {
        return Ok("default".to_owned());
    }
    let bytes = fs::read(path)?;
    let Some(document) = parse(&bytes) else {
        return Ok("default".to_owned());
    };
    Ok(document
        .get("app")
        .and_then(|app| app.get("preset_folder"))
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .unwrap_or("default")
        .to_owned())
}

fn parse(bytes: &[u8]) -> Option<Value> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let mut values = serde_json::Deserializer::from_slice(bytes)
        .into_iter::<Value>()
        .map(Result::ok);
    let value = values.next()??;
    valid(&value).then_some(value)
}

/// `AppConfig.cpp:873-990` walks every section with nlohmann iteration:
/// null and empty containers yield no entries, a scalar yields itself, and
/// keyed iteration or typed `get<T>` on the wrong type throws.
fn valid(value: &Value) -> bool {
    let Value::Object(root) = value else {
        return false;
    };
    root.iter()
        .all(|(section, content)| match section.as_str() {
            "models" => models_valid(content),
            "filaments" => filaments_valid(content),
            "presets" => presets_valid(content),
            "calis" => calis_valid(content),
            "orca_presets" => orca_presets_valid(content),
            "local_machines" => local_machines_valid(content),
            _ => other_section_valid(content),
        })
}

fn values(value: &Value) -> impl Iterator<Item = &Value> {
    let slice: &[Value] = match value {
        Value::Array(items) => items,
        _ => &[],
    };
    let scalar = match value {
        Value::Array(_) | Value::Object(_) | Value::Null => None,
        other => Some(other),
    };
    slice.iter().chain(scalar).chain(
        value
            .as_object()
            .into_iter()
            .flat_map(|object| object.values()),
    )
}

fn object_entries(value: &Value) -> Option<Vec<(&str, &Value)>> {
    match value {
        Value::Null => Some(Vec::new()),
        Value::Array(items) if items.is_empty() => Some(Vec::new()),
        Value::Object(object) => Some(
            object
                .iter()
                .map(|(key, value)| (key.as_str(), value))
                .collect(),
        ),
        _ => None,
    }
}

fn models_valid(value: &Value) -> bool {
    values(value).all(|model| {
        let Some(object) = model.as_object() else {
            return false;
        };
        object.get("vendor").is_some_and(Value::is_string)
            && object.get("model").is_some_and(Value::is_string)
            && object.get("nozzle_diameter").is_some_and(Value::is_string)
    })
}

fn filaments_valid(value: &Value) -> bool {
    values(value).all(Value::is_string)
}

fn presets_valid(value: &Value) -> bool {
    let Some(entries) = object_entries(value) else {
        return false;
    };
    entries.into_iter().all(|(key, value)| {
        if key == "filaments" {
            values(value).all(Value::is_string)
        } else {
            value.is_string()
        }
    })
}

fn calis_valid(value: &Value) -> bool {
    values(value).all(|cali| {
        let Some(object) = cali.as_object() else {
            return true;
        };
        let has = |key: &str| object.contains_key(key);
        let field = |key: &str| object.get(key);
        if has("dev_id") && !field("dev_id").is_some_and(Value::is_string) {
            return false;
        }
        if has("cali_finished") && !field("cali_finished").is_some_and(is_int) {
            return false;
        }
        if has("flow_ratio") && !field("flow_ratio").is_some_and(is_number) {
            return false;
        }
        if has("cache_flow_rate_calibration_type")
            && !field("cache_flow_rate_calibration_type").is_some_and(is_int)
        {
            return false;
        }
        if has("presets") {
            field("presets").is_some_and(cali_presets_valid)
        } else {
            true
        }
    })
}

fn orca_presets_valid(value: &Value) -> bool {
    values(value).all(|model| {
        model
            .as_object()
            .and_then(|object| object.get("machine"))
            .is_some_and(Value::is_string)
    })
}

fn local_machines_valid(value: &Value) -> bool {
    let Some(entries) = object_entries(value) else {
        return false;
    };
    entries.into_iter().all(|(_, machine)| {
        let Some(object) = machine.as_object() else {
            return true;
        };
        [
            "dev_name",
            "dev_ip",
            "printer_type",
            "printer_agent_id",
            "access_code",
        ]
        .into_iter()
        .all(|key| optional(object, key, Value::is_string))
    })
}

fn other_section_valid(value: &Value) -> bool {
    let Some(object) = value.as_object() else {
        return true;
    };
    object.iter().all(|(key, value)| {
        if value.is_boolean() {
            return true;
        }
        match key.as_str() {
            "filament_presets"
            | "filament_colors"
            | "filament_multi_colors"
            | "filament_color_types" => value
                .as_array()
                .is_some_and(|items| items.iter().all(Value::is_string)),
            _ => true,
        }
    })
}

fn optional(
    object: &serde_json::Map<String, Value>,
    key: &str,
    check: impl Fn(&Value) -> bool,
) -> bool {
    !object.contains_key(key) || object.get(key).is_some_and(check)
}

fn is_int(value: &Value) -> bool {
    value.is_number() || value.is_boolean()
}

fn is_number(value: &Value) -> bool {
    value.is_number() || value.is_boolean()
}

fn cali_presets_valid(presets: &Value) -> bool {
    values(presets).all(|preset| {
        let Some(preset) = preset.as_object() else {
            return false;
        };
        preset.get("tray_id").is_some_and(is_int)
            && preset.get("nozzle_diameter").is_some_and(is_number)
            && preset.get("filament_id").is_some_and(Value::is_string)
            && preset.get("setting_id").is_some_and(Value::is_string)
            && preset.get("name").is_some_and(Value::is_string)
            && optional(preset, "extruder_id", is_int)
            && optional(preset, "nozzle_volume_type", is_int)
            && optional(preset, "bed_type", is_int)
            && optional(preset, "nozzle_pos_id", is_int)
            && optional(preset, "nozzle_sn", Value::is_string)
    })
}
