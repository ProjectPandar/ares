use std::collections::BTreeMap;

use super::ProfileDocument;
use serde::{Deserialize, de::value::MapDeserializer};

const SKIP: &str = "is_custom_defined";
// Config.cpp:939–980 matches these metadata keys ASCII case-insensitively.
// The CLI passes load_inherits_to_config=true (Config.cpp:866–872).
const RESERVED: [&str; 11] = [
    "version",
    SKIP,
    "name",
    "url",
    "type",
    "setting_id",
    "filament_id",
    "from",
    "description",
    "instantiation",
    "renamed_from",
];

pub(super) enum ParsedPreset {
    Document(ProfileDocument, bool),
    UnsupportedFrom(Option<String>),
}

/// The document and whether the file names its type.
/// `OrcaSlicer.cpp:2228` checks `from` before reading `name`.
/// Parses metadata from the fields left after the `Config.cpp:939-1058`
/// post-stop pass. An untyped preset missing `name` reaches the caller's
/// `Preset type could not be resolved` check before any name error.
pub(super) fn parse_fields(
    fields: serde_json::Value,
    allow_missing_name: bool,
    decode_strings: bool,
) -> serde_json::Result<ParsedPreset> {
    let serde_json::Value::Object(fields) = fields else {
        return Ok(ParsedPreset::UnsupportedFrom(Some(String::new())));
    };
    let mut canonical = BTreeMap::new();
    for (key, value) in fields {
        match RESERVED.iter().find(|name| key.eq_ignore_ascii_case(name)) {
            Some(&SKIP) => {}
            // Sorted distinct spellings use the first canonical insertion.
            Some(&name) => {
                canonical.entry(name.to_owned()).or_insert(value);
            }
            None => {
                canonical.insert(key, value);
            }
        }
    }
    match canonical.get("from") {
        Some(serde_json::Value::String(from))
            if matches!(from.as_str(), "system" | "User" | "user") => {}
        Some(serde_json::Value::String(from)) => {
            return Ok(ParsedPreset::UnsupportedFrom(Some(from.clone())));
        }
        Some(_) => return Ok(ParsedPreset::UnsupportedFrom(None)),
        None => return Ok(ParsedPreset::UnsupportedFrom(Some(String::new()))),
    }
    let typed = canonical.contains_key("type");
    if !typed && allow_missing_name && !canonical.contains_key("name") {
        canonical.insert("name".to_owned(), serde_json::Value::String(String::new()));
    }
    let deserializer = MapDeserializer::new(canonical.into_iter());
    let document = if decode_strings {
        ProfileDocument::deserialize(deserializer)?
    } else {
        ProfileDocument::deserialize_sanitized(deserializer)?
    };
    Ok(ParsedPreset::Document(document, typed))
}
