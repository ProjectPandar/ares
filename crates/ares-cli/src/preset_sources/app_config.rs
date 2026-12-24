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
    let mut values = serde_json::Deserializer::from_slice(bytes)
        .into_iter::<Value>()
        .map(Result::ok);
    let value = values.next()??;
    valid(&value).then_some(value)
}

fn valid(value: &Value) -> bool {
    let Value::Object(root) = value else {
        return false;
    };
    !root.get("models").is_some_and(|value| !models_valid(value))
        && !root
            .get("presets")
            .is_some_and(|value| !presets_valid(value))
        && !root.get("calis").is_some_and(|value| {
            !value
                .as_array()
                .is_some_and(|items| items.iter().all(Value::is_object))
        })
        && !root.get("orca_presets").is_some_and(|value| {
            !value.as_array().is_some_and(|items| {
                items.iter().all(|item| {
                    item.as_object()
                        .is_some_and(|object| object.get("machine").is_some_and(Value::is_string))
                })
            })
        })
        && !root.get("local_machines").is_some_and(|value| {
            !value
                .as_object()
                .is_some_and(|items| items.values().all(Value::is_object))
        })
}

fn models_valid(value: &Value) -> bool {
    value.as_array().is_some_and(|models| {
        models.iter().all(|model| {
            let Some(model) = model.as_object() else {
                return false;
            };
            model.get("vendor").is_some_and(Value::is_string)
                && model.get("model").is_some_and(Value::is_string)
                && model.get("nozzle_diameter").is_some_and(|nozzles| {
                    nozzles.is_string()
                        || nozzles
                            .as_array()
                            .is_some_and(|items| items.iter().all(Value::is_string))
                })
        })
    })
}

fn presets_valid(value: &Value) -> bool {
    value.as_object().is_some_and(|presets| {
        presets.iter().all(|(key, value)| {
            if key == "filaments" {
                value
                    .as_array()
                    .is_some_and(|items| items.iter().all(Value::is_string))
            } else {
                value.is_string()
            }
        })
    })
}
