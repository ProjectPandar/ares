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

/// The document and whether the file names its type.
pub(super) fn parse(json: &str) -> serde_json::Result<(ProfileDocument, bool)> {
    // Config.cpp:932–941 parses the JSON object before dispatching its keys.
    let Ok(fields) = last_wins_object(json) else {
        return serde_json::from_str(json).map(|document| (document, true));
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
    let typed = canonical.contains_key("type");
    let document = ProfileDocument::deserialize(MapDeserializer::new(canonical.into_iter()))?;
    Ok((document, typed))
}
