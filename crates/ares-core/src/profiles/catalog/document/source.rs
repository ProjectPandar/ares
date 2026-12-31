use std::collections::BTreeMap;

use serde_json::Value;

/// Ownership scope referenced by a preset's `inherits` link
/// (`PresetBundle.cpp:614-688`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PresetInheritanceSource {
    User,
    System,
}

/// Classifies the collections a preset file resolves through: those of its nonempty
/// `inherits` link, or of its type probe when `type` is missing (`OrcaSlicer.cpp:2118-2152`).
pub fn preset_inheritance_source(
    json: &str,
) -> Result<Option<PresetInheritanceSource>, crate::SliceError> {
    let invalid_json =
        |error| crate::SliceError::InvalidInput(format!("invalid preset JSON: {error}"));
    let value = crate::profiles::parse_preset_json(json).map_err(invalid_json)?;
    let Value::Object(fields) = value else {
        return Ok(None);
    };
    let fields: BTreeMap<String, Value> = fields.into_iter().collect();
    let typed = fields.keys().any(|key| key.eq_ignore_ascii_case("type"));
    if typed && !has_parent(fields.get("inherits")) {
        return Ok(None);
    }
    Ok(from_marker(&fields)
        .and_then(|(key, value, collision)| classify_from(value, key == "from" || collision)))
}

fn has_parent(inherits: Option<&Value>) -> bool {
    inherits
        .and_then(Value::as_str)
        .is_some_and(|name| !name.is_empty())
}

fn from_marker(fields: &BTreeMap<String, Value>) -> Option<(&str, &Value, bool)> {
    // Config.cpp:940–941,965–966 keeps the first spelling in std::map order.
    let mut spellings = fields
        .iter()
        .filter(|(key, _)| key.eq_ignore_ascii_case("from"));
    let (key, value) = spellings.next()?;
    Some((key.as_str(), value, spellings.next().is_some()))
}

fn classify_from(value: &Value, accept_system: bool) -> Option<PresetInheritanceSource> {
    match value.as_str() {
        Some(value) if value.eq_ignore_ascii_case("user") => Some(PresetInheritanceSource::User),
        Some(value) if accept_system && value.eq_ignore_ascii_case("system") => {
            Some(PresetInheritanceSource::System)
        }
        _ => None,
    }
}

pub(in crate::profiles) fn fold_inherited_from(fields: &mut BTreeMap<String, Value>) {
    if has_parent(fields.get("inherits"))
        && let Some((_, value, true)) = from_marker(fields)
    {
        let value = value.clone();
        fields.retain(|key, _| !key.eq_ignore_ascii_case("from"));
        fields.insert("from".to_owned(), value);
    }
}
