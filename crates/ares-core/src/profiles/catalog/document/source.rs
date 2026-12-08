use serde::{
    Deserialize, Deserializer,
    de::{IgnoredAny, MapAccess, Visitor},
};

use super::ProfileDocument;

/// Ownership scope referenced by a preset's `inherits` link
/// (`PresetBundle.cpp:614-688`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PresetInheritanceSource {
    User,
    System,
}

/// Inspects a preset JSON file's `inherits` and `from` metadata without
/// materializing the full option map.
pub fn preset_inheritance_source(
    json: &str,
) -> Result<Option<PresetInheritanceSource>, crate::SliceError> {
    #[derive(Deserialize)]
    struct Header {
        #[serde(default)]
        inherits: Option<serde_json::Value>,
        #[serde(default, deserialize_with = "present_from")]
        from: Option<serde_json::Value>,
    }
    fn present_from<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<serde_json::Value>, D::Error> {
        serde_json::Value::deserialize(deserializer).map(Some)
    }
    let invalid_json =
        |error| crate::SliceError::InvalidInput(format!("invalid preset JSON: {error}"));
    let header: Header = serde_json::from_str(json).map_err(invalid_json)?;
    if header
        .inherits
        .as_ref()
        .and_then(serde_json::Value::as_str)
        .is_none_or(str::is_empty)
    {
        return Ok(None);
    }
    if !json.trim_start().starts_with('{') {
        return Ok(header
            .from
            .as_ref()
            .and_then(|from| classify_from(from, true)));
    }
    preset_from_marker(json)
        .map(|marker| {
            marker.and_then(|marker| classify_from(&marker.value, marker.system_marker_allowed))
        })
        .map_err(invalid_json)
}

fn preset_from_marker(json: &str) -> serde_json::Result<Option<PresetFromMarker>> {
    serde_json::Deserializer::from_str(json).deserialize_map(PresetFromVisitor)
}

fn classify_from(
    value: &serde_json::Value,
    accept_system: bool,
) -> Option<PresetInheritanceSource> {
    match value.as_str() {
        Some("user" | "User") => Some(PresetInheritanceSource::User),
        Some("system") if accept_system => Some(PresetInheritanceSource::System),
        _ => None,
    }
}

struct PresetFromMarker {
    value: serde_json::Value,
    collision: bool,
    system_marker_allowed: bool,
}

#[derive(Default)]
struct PresetSpelling {
    winner: Option<(String, serde_json::Value)>,
}

impl PresetSpelling {
    fn read<'de, A: MapAccess<'de>>(&mut self, map: &mut A, key: String) -> Result<(), A::Error> {
        // Config.cpp:940–941,965–966 keeps the first spelling in std::map order.
        let winner = self.winner.as_ref().map(|(key, _)| key.as_str());
        if winner.is_some_and(|winner| key.as_str() > winner) {
            map.next_value::<IgnoredAny>()?;
            return Ok(());
        }
        self.winner = Some((key, map.next_value()?));
        Ok(())
    }
}

struct PresetFromVisitor;

impl<'de> Visitor<'de> for PresetFromVisitor {
    type Value = Option<PresetFromMarker>;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("a preset object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut spelling = PresetSpelling::default();
        let mut collision = false;
        let mut repeated = false;
        while let Some(key) = map.next_key::<String>()? {
            if !key.eq_ignore_ascii_case("from") {
                map.next_value::<IgnoredAny>()?;
                continue;
            }
            if let Some((winner, _)) = &spelling.winner {
                collision |= key != *winner;
                repeated = true;
            }
            spelling.read(&mut map, key)?;
        }
        let Some((key, value)) = spelling.winner else {
            return Ok(None);
        };
        if repeated && !collision {
            return Ok(None);
        }
        Ok(Some(PresetFromMarker {
            value,
            collision,
            system_marker_allowed: key == "from" || collision,
        }))
    }
}

impl ProfileDocument {
    pub(in crate::profiles) fn apply_inherited_from_collision(
        &mut self,
        json: &str,
    ) -> serde_json::Result<()> {
        if self
            .inherits
            .as_deref()
            .is_some_and(|name| !name.is_empty())
            && self
                .fields
                .keys()
                .any(|key| key != "from" && key.eq_ignore_ascii_case("from"))
            && let Some(marker) = preset_from_marker(json)?.filter(|marker| marker.collision)
        {
            self.fields
                .retain(|key, _| !key.eq_ignore_ascii_case("from"));
            self.fields
                .insert("from".to_owned(), serde_json::from_value(marker.value)?);
        }
        Ok(())
    }
}
