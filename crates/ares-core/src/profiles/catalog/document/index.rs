//! Explicit vendor manifest decoding (`PresetBundle.cpp:8197-8278`).

use serde_json::Value;

use super::{VendorEntry, VendorIndex, VendorModelEntry};
use crate::{PresetFileFailure, SliceError};

const INVALID_ITERATOR_207: &str =
    "[json.exception.invalid_iterator.207] cannot use key() for non-object iterators";

pub(super) fn decode_explicit_vendor_index(
    vendor: &str,
    value: Value,
) -> Result<(VendorIndex, usize), SliceError> {
    let fields = match value {
        Value::Object(fields) => fields,
        Value::Null => return Ok((empty_index(), 0)),
        Value::Array(items) if items.is_empty() => return Ok((empty_index(), 0)),
        _ => {
            return Err(SliceError::InvalidPresetFile(PresetFileFailure::Message(
                INVALID_ITERATOR_207.to_owned(),
            )));
        }
    };
    let mut index = empty_index();
    let mut errors = 0;
    // PresetBundle.cpp:8235-8278 walks keys in nlohmann std::map (BTreeMap) order.
    for (spelling, value) in fields {
        if spelling.eq_ignore_ascii_case("version") {
            let text = require_string(&value)?;
            if crate::project::preset_version::parse(text).is_none() {
                return Err(SliceError::VendorVersionInvalid {
                    vendor: vendor.to_owned(),
                    version: text.to_owned(),
                });
            }
            index.version = text.to_owned();
        } else if spelling.eq_ignore_ascii_case("url") {
            let _ = require_string(&value)?;
        } else if spelling.eq_ignore_ascii_case("description") {
            // Native only logs description and accepts any JSON type.
        } else if spelling.eq_ignore_ascii_case("name") {
            index.name = require_string(&value)?.to_owned();
        } else if spelling.eq_ignore_ascii_case("machine_model_list") {
            collect_subfiles(value, &mut errors, |name, sub_path| {
                index
                    .machine_model_list
                    .push(VendorModelEntry { name, sub_path });
            });
        } else if spelling.eq_ignore_ascii_case("process_list") {
            collect_subfiles(value, &mut errors, |name, sub_path| {
                index
                    .process_list
                    .push(VendorEntry::from_name_and_subpath(name, sub_path));
            });
        } else if spelling.eq_ignore_ascii_case("filament_list") {
            collect_subfiles(value, &mut errors, |name, sub_path| {
                index
                    .filament_list
                    .push(VendorEntry::from_name_and_subpath(name, sub_path));
            });
        } else if spelling.eq_ignore_ascii_case("machine_list") {
            collect_subfiles(value, &mut errors, |name, sub_path| {
                index
                    .machine_list
                    .push(VendorEntry::from_name_and_subpath(name, sub_path));
            });
        }
    }
    Ok((index, errors))
}

fn empty_index() -> VendorIndex {
    VendorIndex {
        name: String::new(),
        version: String::new(),
        machine_model_list: Vec::new(),
        machine_list: Vec::new(),
        process_list: Vec::new(),
        filament_list: Vec::new(),
    }
}

fn require_string(value: &Value) -> Result<&str, SliceError> {
    value.as_str().ok_or_else(|| {
        SliceError::InvalidPresetFile(PresetFileFailure::Message(format!(
            "[json.exception.type_error.302] type must be string, but is {}",
            nlohmann_type_name(value)
        )))
    })
}

fn nlohmann_type_name(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

/// `PresetBundle.cpp:8197-8229` (`get_name_and_subpath`): counts invalid list,
/// item, or field types into `m_errors` without aborting the manifest walk.
fn collect_subfiles(value: Value, errors: &mut usize, mut push: impl FnMut(String, String)) {
    let Value::Array(items) = value else {
        *errors += 1;
        return;
    };
    for item in items {
        let Value::Object(fields) = item else {
            *errors += 1;
            continue;
        };
        let mut name = String::new();
        let mut sub_path = String::new();
        for (key, field_value) in fields {
            let Value::String(text) = field_value else {
                *errors += 1;
                continue;
            };
            if key.eq_ignore_ascii_case("name") {
                name = text;
            } else if key.eq_ignore_ascii_case("sub_path") {
                sub_path = text;
            }
        }
        if !name.is_empty() && !sub_path.is_empty() {
            push(name, sub_path);
        }
    }
}
