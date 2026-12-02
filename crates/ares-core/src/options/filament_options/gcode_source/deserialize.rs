use std::fmt;

use serde::{Deserialize, Deserializer, de::Visitor};

use super::{FilamentGCodeSourceOptions, FilamentGCodeSourceOptionsBuilder};

impl<'de> Deserialize<'de> for FilamentGCodeSourceOptions {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer.deserialize_map(GCodeSourceVisitor)
    }
}

struct GCodeSourceVisitor;

impl<'de> Visitor<'de> for GCodeSourceVisitor {
    type Value = FilamentGCodeSourceOptions;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Orca GCodeConfig filament options")
    }

    fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: serde::de::MapAccess<'de>,
    {
        let mut builder = FilamentGCodeSourceOptionsBuilder::default();
        while let Some(key) = map.next_key::<String>()? {
            if !builder.deserialize_known_field(&key, &mut map)? {
                return Err(serde::de::Error::unknown_field(
                    &key,
                    &FilamentGCodeSourceOptions::DECLARATION_ORDER,
                ));
            }
        }
        Ok(builder.resolve())
    }
}
