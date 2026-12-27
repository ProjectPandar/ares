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

/// Runs the preset `load_from_json` scalar boundary in one pass, returning the
/// normalized JSON for the core loader plus warnings/log events for the CLI.
pub fn sanitize_preset_document(json: &str) -> Result<SanitizedPresetDocument, String> {
    let mut fields: std::collections::BTreeMap<
        String,
        crate::project::raw_settings::RawConfigValue,
    > = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let mut scalar_check = fields.clone();
    crate::options::json_deserialize::validate_document_scalars(&mut scalar_check)?;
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
    let mut derived_support_style = false;
    let mut derived_is_infill_first = false;
    let mut legacy_fields = std::collections::BTreeMap::new();
    for (key, value) in fields {
        if let crate::project::raw_settings::RawConfigValue::Text(text) = &value {
            if key == "support_type" && text == "hybrid(auto)" {
                derived_support_style = true;
            } else if crate::options::legacy::handle_legacy_derived(&key, text).is_some() {
                derived_is_infill_first = true;
            }
        }
        if let Some((key, value)) = legacy_preset_field((key, value)) {
            legacy_fields.insert(key, value);
        }
    }
    let mut fields = legacy_fields;
    let substitutions =
        crate::options::json_deserialize::normalize_unknown_wire_substitutions(&mut fields);
    // Config.cpp:990-1005,1066-1076: post-loop legacy derivations override any
    // explicit `support_style` / `is_infill_first` in the same JSON document.
    if derived_support_style {
        fields.insert(
            "support_style".to_owned(),
            crate::project::raw_settings::RawConfigValue::Text("tree_hybrid".to_owned()),
        );
    }
    if derived_is_infill_first {
        fields.insert(
            "is_infill_first".to_owned(),
            crate::project::raw_settings::RawConfigValue::Text("1".to_owned()),
        );
    }
    if let Some(reason) = thumbnail_error(&fields) {
        return Err(reason);
    }
    let json = serde_json::to_string(&fields).map_err(|error| error.to_string())?;
    Ok(SanitizedPresetDocument {
        json,
        substitutions,
        invalid_json_types,
    })
}
