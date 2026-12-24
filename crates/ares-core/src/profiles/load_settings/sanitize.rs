/// Parses one preset JSON document through the same `ConfigBase::load_from_json`
/// boundary used for `--load-settings`/`--load-filaments`, returning the
/// upstream scalar/deserialization reason without the CLI file wrapper.
/// One preset document after the scalar load pass and enum/bool/unknown-JSON
/// substitutions of `ConfigBase::load_from_json`.
pub struct SanitizedPresetDocument {
    pub json: String,
    pub substitutions: Vec<crate::ConfigSubstitution>,
    pub invalid_json_types: Vec<String>,
}

fn preset_metadata_key(key: &str) -> bool {
    [
        "version",
        "is_custom_defined",
        "name",
        "url",
        "type",
        "setting_id",
        "filament_id",
        "from",
        "description",
        "instantiation",
        "renamed_from",
        "inherits",
        "includes",
    ]
    .iter()
    .any(|name| key.eq_ignore_ascii_case(name))
}

fn legacy_preset_field(
    (key, mut value): (String, crate::project::raw_settings::RawConfigValue),
) -> Option<(String, crate::project::raw_settings::RawConfigValue)> {
    let crate::project::raw_settings::RawConfigValue::Text(text) = &mut value else {
        return Some((key, value));
    };
    let mut target_key = key.clone();
    let mut target_text = text.clone();
    crate::options::legacy::handle_legacy(&mut target_key, &mut target_text);
    if target_key == key && target_text == *text {
        return Some((key, value));
    }
    *text = target_text;
    (!target_key.is_empty()).then_some((target_key, value))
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

/// Runs the preset `load_from_json` scalar boundary in one pass, returning the
/// normalized JSON for the core loader plus warnings/log events for the CLI.
pub fn sanitize_preset_document(json: &str) -> Result<SanitizedPresetDocument, String> {
    let mut fields: std::collections::BTreeMap<
        String,
        crate::project::raw_settings::RawConfigValue,
    > = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let mut invalid_json_types = Vec::new();
    fields.retain(|key, value| {
        if !preset_metadata_key(key)
            && matches!(
                value,
                crate::project::raw_settings::RawConfigValue::Number(_)
                    | crate::project::raw_settings::RawConfigValue::Flag(_)
                    | crate::project::raw_settings::RawConfigValue::Object(_)
                    | crate::project::raw_settings::RawConfigValue::Null
            )
        {
            invalid_json_types.push(key.clone());
            false
        } else {
            true
        }
    });
    let mut legacy_fields = std::collections::BTreeMap::new();
    for (key, value) in fields {
        if let Some((key, value)) = legacy_preset_field((key, value)) {
            legacy_fields.insert(key, value);
        }
    }
    let mut fields = legacy_fields;
    for (key, value) in fields.iter_mut() {
        let Some(definition) = crate::options::registry::option_definition(key) else {
            continue;
        };
        if let crate::project::raw_settings::RawConfigValue::Text(text) = value {
            let original = text.clone();
            if let Some(updated) = normalize_preset_scalar(definition.kind, &original)
                .map_err(|_| format!("Invalid value provided for parameter {key}: {original}"))?
            {
                *text = updated;
            }
        }
        if let Some(error) =
            crate::options::json_deserialize::bool_vector_wire_error(definition, value)
        {
            return Err(error);
        }
    }
    let mut scalar_check = fields.clone();
    crate::options::json_deserialize::validate_document_scalars(&mut scalar_check)?;
    let substitutions =
        crate::options::json_deserialize::normalize_unknown_wire_substitutions(&mut fields);
    let json = serde_json::to_string(&fields).map_err(|error| error.to_string())?;
    Ok(SanitizedPresetDocument {
        json,
        substitutions,
        invalid_json_types,
    })
}
