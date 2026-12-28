use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::{Value, ser::PrettyFormatter};

use crate::OptionValueKind;
use crate::SliceError;
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

use super::{applied, from_token, full_print_config_default, invalid};

pub(crate) fn write_process_preset(
    raw: &ProjectSettingsRaw,
    name: &str,
    compatible_printers: &RawConfigValue,
    inherits: &str,
) -> Result<Vec<u8>, SliceError> {
    let mut output = BTreeMap::new();
    for def in crate::option_definitions() {
        if !crate::profiles::is_print_option(def.key) {
            continue;
        }
        let value = match raw.get(def.key) {
            Some(value) => applied(
                def.key,
                def.kind,
                value.clone(),
                raw.interrupted_key() == Some(def.key),
            )?,
            None if def.full_config_default && full_print_config_default(def.key) => {
                from_token(def.kind, def.default_wire_value)?
            }
            None => continue,
        };
        output.insert(def.key.to_owned(), value);
    }
    output.insert(
        "print_settings_id".to_owned(),
        Value::String(name.to_owned()),
    );
    output.insert(
        "compatible_printers".to_owned(),
        applied(
            "compatible_printers",
            OptionValueKind::Strings,
            compatible_printers.clone(),
            false,
        )?,
    );
    output.insert("inherits".to_owned(), Value::String(inherits.to_owned()));
    for (key, value) in [("from", "project"), ("name", name), ("version", "0.0.0.0")] {
        output.insert(key.to_owned(), Value::String(value.to_owned()));
    }
    let mut bytes = Vec::new();
    let mut serializer =
        serde_json::Serializer::with_formatter(&mut bytes, PrettyFormatter::with_indent(b"\t"));
    output
        .serialize(&mut serializer)
        .map_err(|error| invalid(error.to_string()))?;
    bytes.push(b'\n');
    Ok(bytes)
}

/// Copy a loaded project-embedded process preset for a second machine switch:
/// append `(auto)` to its name and the new printer to `compatible_printers`
/// (`OrcaSlicer.cpp:3009-3054`).
pub(crate) fn append_auto_process_preset(
    bytes: &[u8],
    new_name: &str,
    printer: &str,
) -> Result<Vec<u8>, SliceError> {
    let mut value: Value = serde_json::from_slice(crate::profiles::without_utf8_bom(bytes))
        .map_err(|error| invalid(error.to_string()))?;
    let object = value
        .as_object_mut()
        .ok_or_else(|| invalid("embedded process preset is not an object".to_owned()))?;
    object.insert("name".to_owned(), Value::String(new_name.to_owned()));
    object.insert(
        "print_settings_id".to_owned(),
        Value::String(new_name.to_owned()),
    );
    let compatible = object
        .entry("compatible_printers".to_owned())
        .or_insert_with(|| Value::Array(Vec::new()));
    let printers = compatible
        .as_array_mut()
        .ok_or_else(|| invalid("embedded process compatible_printers is not a list".to_owned()))?;
    if !printers.iter().any(|entry| entry.as_str() == Some(printer)) {
        printers.push(Value::String(printer.to_owned()));
    }
    let mut bytes = Vec::new();
    let mut serializer =
        serde_json::Serializer::with_formatter(&mut bytes, PrettyFormatter::with_indent(b"\t"));
    value
        .serialize(&mut serializer)
        .map_err(|error| invalid(error.to_string()))?;
    bytes.push(b'\n');
    Ok(bytes)
}
