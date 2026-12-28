use std::collections::BTreeMap;

use super::ProfileDocument;
use crate::profiles::catalog::last_wins_object;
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
    InvalidName,
}

/// The document and whether the file names its type.
/// `OrcaSlicer.cpp:2228` checks `from` before reading `name`.
pub(super) fn parse(json: &str) -> serde_json::Result<ParsedPreset> {
    parse_with_missing_name(json, false)
}

pub(super) fn parse_for_downward(json: &str) -> serde_json::Result<ParsedPreset> {
    parse_with_missing_name(json, true)
}

fn parse_with_missing_name(
    json: &str,
    allow_missing_name: bool,
) -> serde_json::Result<ParsedPreset> {
    // Config.cpp:932–941 parses the JSON object before dispatching its keys.
    let Ok(fields) = last_wins_object(json) else {
        return serde_json::from_str(json).map(|document| ParsedPreset::Document(document, true));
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
    match canonical.get("name") {
        Some(serde_json::Value::String(_)) => {}
        Some(_) => return Ok(ParsedPreset::InvalidName),
        None if allow_missing_name => {
            canonical.insert("name".to_owned(), serde_json::Value::String(String::new()));
        }
        None => {}
    }
    let typed = canonical.contains_key("type");
    let document = ProfileDocument::deserialize(MapDeserializer::new(canonical.into_iter()))?;
    Ok(ParsedPreset::Document(document, typed))
}
