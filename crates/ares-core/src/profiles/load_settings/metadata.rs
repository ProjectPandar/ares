use std::fmt;

use serde::{
    Deserialize, Deserializer,
    de::{
        DeserializeSeed, IgnoredAny, IntoDeserializer, MapAccess, Visitor,
        value::MapAccessDeserializer,
    },
};

use super::{ProfileDocument, RawConfigValue};

const SKIP: &str = "is_custom_defined";
// Config.cpp:939–960,962–980: these metadata arms match ASCII case-insensitively.
// The CLI passes load_inherits_to_config=true (Config.cpp:866–872), so
// inherits and include are not matched by their guarded metadata arms.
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

fn reserved_index(key: &str) -> Option<usize> {
    RESERVED
        .iter()
        .position(|name| key.eq_ignore_ascii_case(name))
}

pub(super) fn parse(json: &str) -> serde_json::Result<ProfileDocument> {
    // Plan before rewriting so the order of keys cannot hide a collision or a parent.
    let scan = serde_json::Deserializer::from_str(json).deserialize_map(ScanKeys);
    let Ok(winners) = scan else {
        return serde_json::from_str(json);
    };
    let rewrite = winners.iter().enumerate().any(|(index, winner)| {
        winner
            .as_ref()
            .is_some_and(|key| key != RESERVED[index] || index == reserved_index(SKIP).unwrap())
    });
    if !rewrite {
        let mut document: ProfileDocument = serde_json::from_str(json)?;
        document.apply_inherited_from_collision(json)?;
        return Ok(document);
    }
    let mut input = serde_json::Deserializer::from_str(json);
    let document = input.deserialize_map(RewriteKeys(&winners))?;
    input.end()?;
    Ok(document)
}

type RewritePlan = [Option<String>; RESERVED.len()];
struct ScanKeys;

impl<'de> Visitor<'de> for ScanKeys {
    type Value = RewritePlan;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a preset object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut winners: RewritePlan = std::array::from_fn(|_| None);
        let mut flat = true;
        while let Some(key) = map.next_key::<String>()? {
            if let Some(index) = reserved_index(&key)
                && winners[index]
                    .as_ref()
                    .is_none_or(|winner| key.as_bytes() < winner.as_bytes())
            {
                winners[index] = Some(key.clone());
            }
            flat &= match key.as_str() {
                "inherits" => map
                    .next_value::<Option<String>>()?
                    .as_deref()
                    .is_none_or(str::is_empty),
                "include" => {
                    matches!(map.next_value()?, RawConfigValue::List(values) if values.is_empty())
                }
                _ => {
                    map.next_value::<IgnoredAny>()?;
                    true
                }
            };
        }
        Ok(if flat {
            winners
        } else {
            std::array::from_fn(|_| None)
        })
    }
}

struct RewriteKeys<'a>(&'a RewritePlan);

impl<'de> Visitor<'de> for RewriteKeys<'_> {
    type Value = ProfileDocument;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a preset object")
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        ProfileDocument::deserialize(MapAccessDeserializer::new(ReservedKeys {
            map,
            rewrite: self.0,
        }))
    }
}

struct ReservedKeys<'a, A> {
    map: A,
    rewrite: &'a RewritePlan,
}

impl<'de, A: MapAccess<'de>> MapAccess<'de> for ReservedKeys<'_, A> {
    type Error = A::Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, Self::Error> {
        while let Some(key) = self.map.next_key::<String>()? {
            let canonical = reserved_index(&key).and_then(|index| {
                (self.rewrite[index].as_deref() == Some(key.as_str())).then_some(RESERVED[index])
            });
            match canonical {
                Some(SKIP) => {
                    self.map.next_value::<IgnoredAny>()?;
                }
                Some(name) => return seed.deserialize(name.into_deserializer()).map(Some),
                None if reserved_index(&key).is_some() => {
                    self.map.next_value::<IgnoredAny>()?;
                }
                None => return seed.deserialize(key.into_deserializer()).map(Some),
            }
        }
        Ok(None)
    }

    fn next_value_seed<V: DeserializeSeed<'de>>(
        &mut self,
        seed: V,
    ) -> Result<V::Value, Self::Error> {
        self.map.next_value_seed(seed)
    }
}
