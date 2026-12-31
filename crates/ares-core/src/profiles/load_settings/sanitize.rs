use crate::project::raw_settings::RawConfigValue;
/// Parses one preset JSON document through the same `ConfigBase::load_from_json`
/// boundary used for `--load-settings`/`--load-filaments`, returning the
/// upstream scalar/deserialization reason without the CLI file wrapper.
/// One preset document after the scalar load pass and enum/bool/unknown-JSON
/// substitutions of `ConfigBase::load_from_json`.
pub struct SanitizedPresetDocument {
    pub json: String,
    pub substitutions: Vec<crate::ConfigSubstitution>,
    pub invalid_json_types: Vec<String>,
    pub invalid_json_array: Option<String>,
    pub root_non_object: bool,
}

/// Why `ConfigBase::load_from_json` rejects one preset document.
pub enum PresetDocumentError {
    /// Malformed JSON, or a thumbnail list checked after every option has loaded.
    Document(String),
    /// One option's value.
    OptionValue(String),
}

impl std::fmt::Display for PresetDocumentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (Self::Document(reason) | Self::OptionValue(reason)) = self;
        f.write_str(reason)
    }
}

fn preset_metadata_key(key: &str) -> bool {
    [
        "version",
        "name",
        "url",
        "type",
        "setting_id",
        "filament_id",
        "from",
        "description",
        "instantiation",
        "renamed_from",
    ]
    .iter()
    .any(|name| key.eq_ignore_ascii_case(name))
}

fn preserved_profile_key(key: &str) -> bool {
    ["include", "includes"]
        .iter()
        .any(|name| key.eq_ignore_ascii_case(name))
}

/// `Config.cpp:886-929` (`parse_str_arr`): every element must share one JSON
/// type and be either a string or a nested valid string/array list.
fn valid_str_arr(items: &[crate::project::raw_settings::RawConfigValue]) -> bool {
    use crate::project::raw_settings::RawConfigValue as Value;
    let mut kind: Option<u8> = None;
    for item in items {
        let item_kind = match item {
            Value::Text(_) => 0,
            Value::List(_) => 1,
            _ => return false,
        };
        if let Some(expected) = kind {
            if expected != item_kind {
                return false;
            }
        } else {
            kind = Some(item_kind);
        }
    }
    items.iter().all(|item| match item {
        Value::Text(_) => true,
        Value::List(nested) => valid_str_arr(nested),
        _ => false,
    })
}

fn legacy_preset_field(
    (key, mut value): (String, crate::project::raw_settings::RawConfigValue),
) -> Option<(String, crate::project::raw_settings::RawConfigValue)> {
    let crate::project::raw_settings::RawConfigValue::Text(text) = &mut value else {
        return Some((key, value));
    };
    let mut target_key = key.clone();
    let mut target_text = text.clone();
    crate::options::legacy::handle_legacy_scalar(&mut target_key, &mut target_text);
    if target_key == key && target_text == *text {
        return Some((key, value));
    }
    *text = target_text;
    (!target_key.is_empty()).then_some((target_key, value))
}

/// `Config.cpp:1151-1153`: the thumbnail list is checked after every option has loaded.
fn thumbnail_error(
    fields: &std::collections::BTreeMap<String, crate::project::raw_settings::RawConfigValue>,
) -> Option<String> {
    use crate::{options::registry::OptionValueKind, project::raw_settings::RawConfigValue};

    let thumbnails = match fields.get("thumbnails")? {
        RawConfigValue::Text(text) => text.clone(),
        RawConfigValue::List(values) => {
            crate::options::json_deserialize::encode_array(OptionValueKind::String, values).ok()?
        }
        _ => return None,
    };
    let format = match fields.get("thumbnails_format") {
        Some(RawConfigValue::Text(format)) => Some(format.as_str()),
        _ => None,
    };
    crate::gcode_thumbnails::thumbnail_load_error(&thumbnails, format)
}

fn normalize_preset_scalar(
    kind: crate::options::registry::OptionValueKind,
    text: &str,
) -> Result<Option<String>, String> {
    use crate::options::registry::OptionValueKind as Kind;
    match kind {
        Kind::Float | Kind::Int | Kind::Percent | Kind::FloatOrPercent => {
            crate::options::json_deserialize::normalize_scalar_number(kind, text).map(Some)
        }
        Kind::String => crate::options::model_config_deserialize::wire::decode_scalar_string(text)
            .map(Some)
            .map_err(|_| String::new()),
        _ => Ok(None),
    }
}

fn load_field(
    key: String,
    mut value: RawConfigValue,
    substitutions: &mut Vec<crate::ConfigSubstitution>,
) -> Result<(String, RawConfigValue), String> {
    if let Some(definition) = crate::options::registry::option_definition(&key) {
        if let RawConfigValue::Text(text) = &mut value {
            let original = text.clone();
            if let Some(updated) = normalize_preset_scalar(definition.kind, &original)
                .map_err(|_| format!("Invalid value provided for parameter {key}: {original}"))?
            {
                *text = updated;
            }
        }
        if let Some(error) =
            crate::options::json_deserialize::non_nullable_vector_nil_error(definition, &value)
        {
            return Err(error);
        }
        if let Some(error) =
            crate::options::json_deserialize::bool_vector_wire_error(definition, &value)
        {
            return Err(error);
        }
    }
    if let Some(record) = crate::options::json_deserialize::normalize_wire_entry(&key, &mut value) {
        substitutions.push(record);
    }
    Ok((key, value))
}

/// Runs the preset `load_from_json` scalar boundary in one pass, returning the
/// normalized JSON for the core loader plus warnings/log events for the CLI.
pub fn sanitize_preset_document(
    json: &str,
) -> Result<SanitizedPresetDocument, PresetDocumentError> {
    let json = json.strip_prefix('\u{feff}').unwrap_or(json);
    let root: RawConfigValue = crate::nlohmann_json::parse_prefer_serde(json.as_bytes())
        .map_err(PresetDocumentError::Document)?;
    let RawConfigValue::Object(raw_fields) = root else {
        return Ok(SanitizedPresetDocument {
            json: json.to_owned(),
            substitutions: Vec::new(),
            invalid_json_types: Vec::new(),
            invalid_json_array: None,
            root_non_object: true,
        });
    };
    let mut invalid_json_types = Vec::new();
    let mut invalid_json_array = None;
    let mut derived_support_style = false;
    let mut derived_is_infill_first = false;
    let mut fields = std::collections::BTreeMap::new();
    let mut substitutions = Vec::new();
    // Config.cpp:939-1058 walks keys in BTreeMap order, skipping invalid scalar
    // JSON types and breaking out of the loop on the first invalid JSON array.
    for (key, value) in raw_fields {
        if key.eq_ignore_ascii_case("is_custom_defined") {
            continue;
        }
        if preset_metadata_key(&key) {
            if !matches!(value, RawConfigValue::Text(_)) {
                return Err(PresetDocumentError::Document(format!(
                    "Invalid type of metadata {key}"
                )));
            }
            fields.insert(key, value);
            continue;
        }
        if preserved_profile_key(&key) {
            fields.insert(key, value);
            continue;
        }
        match value {
            RawConfigValue::Number(_)
            | RawConfigValue::Flag(_)
            | RawConfigValue::Object(_)
            | RawConfigValue::Null => {
                invalid_json_types.push(key);
            }
            RawConfigValue::List(items) => {
                let mut lookup_key = key.clone();
                let mut ignored = String::new();
                crate::options::legacy::handle_legacy_scalar(&mut lookup_key, &mut ignored);
                if lookup_key.is_empty() {
                    continue;
                }
                if !valid_str_arr(&items) {
                    invalid_json_array = Some(key);
                    break;
                }
                let Some((target_key, value)) =
                    crate::project::raw_settings::normalize_legacy_array(key, items)
                else {
                    continue;
                };
                if let Some(definition) = crate::options::registry::option_definition(&target_key)
                    && definition.kind == crate::options::registry::OptionValueKind::Strings
                    && let RawConfigValue::Text(wire) = &value
                    && crate::options::json_deserialize::decode(definition.kind, wire).is_err()
                {
                    return Err(PresetDocumentError::OptionValue(format!(
                        "Invalid value provided for parameter {target_key}: {wire}"
                    )));
                }
                let (key, value) = load_field(target_key, value, &mut substitutions)
                    .map_err(PresetDocumentError::OptionValue)?;
                fields.insert(key, value);
            }
            RawConfigValue::Text(text) => {
                if key == "support_type" && text == "hybrid(auto)" {
                    derived_support_style = true;
                } else if crate::options::legacy::handle_legacy_derived(&key, &text).is_some() {
                    derived_is_infill_first = true;
                }
                if let Some((target_key, value)) =
                    legacy_preset_field((key, RawConfigValue::Text(text)))
                {
                    let (key, value) = load_field(target_key, value, &mut substitutions)
                        .map_err(PresetDocumentError::OptionValue)?;
                    fields.insert(key, value);
                }
            }
        }
    }
    // Config.cpp:990-1005,1066-1076: post-loop legacy derivations override any
    // explicit `support_style` / `is_infill_first` in the same JSON document.
    if derived_support_style {
        fields.insert(
            "support_style".to_owned(),
            RawConfigValue::Text("tree_hybrid".to_owned()),
        );
    }
    if derived_is_infill_first {
        fields.insert(
            "is_infill_first".to_owned(),
            RawConfigValue::Text("1".to_owned()),
        );
    }
    if let Some(reason) = thumbnail_error(&fields) {
        return Err(PresetDocumentError::Document(reason));
    }
    let json = serde_json::to_string(&fields)
        .map_err(|error| PresetDocumentError::Document(error.to_string()))?;
    Ok(SanitizedPresetDocument {
        json,
        substitutions,
        invalid_json_types,
        invalid_json_array,
        root_non_object: false,
    })
}
