use std::collections::BTreeMap;

use serde::{
    Deserializer,
    de::{
        IntoDeserializer, Visitor,
        value::{BorrowedStrDeserializer, MapAccessDeserializer, MapDeserializer, SeqDeserializer},
    },
};

use super::{ProjectSettingsRaw, RawConfigValue};
use crate::options::{
    json_deserialize::{EmbeddedLoadError, decode},
    mixed_gradient,
    registry::OptionValueKind,
};

impl ProjectSettingsRaw {
    pub(crate) fn from_embedded_json(
        bytes: &[u8],
    ) -> Result<(Self, Vec<crate::ConfigSubstitution>), EmbeddedLoadError> {
        Self::from_embedded(bytes, true)
    }

    /// A malformed value ends the load of an embedded preset like Native (`Config.cpp:1054-1058`).
    pub(in crate::project) fn from_embedded_preset_json(
        bytes: &[u8],
    ) -> Result<Self, EmbeddedLoadError> {
        Self::from_embedded(bytes, false).map(|(raw, _)| raw)
    }

    fn from_embedded(
        bytes: &[u8],
        reset_malformed: bool,
    ) -> Result<(Self, Vec<crate::ConfigSubstitution>), EmbeddedLoadError> {
        let mut raw = Self::from_stream_json(bytes)?;
        let substitutions = raw.load_embedded_values(reset_malformed)?;
        if !raw.load_interrupted()
            && let Some(curves) = raw.0.get_mut("filament_mixed_gradient_curve")
        {
            sanitize_embedded_curves(curves);
        }
        Ok((raw, substitutions))
    }

    pub(crate) fn from_stream_json(bytes: &[u8]) -> Result<Self, EmbeddedLoadError> {
        let map: BTreeMap<String, RawConfigValue> =
            crate::nlohmann_json::parse_prefer_serde(bytes).map_err(EmbeddedLoadError::Parse)?;
        Ok(Self(map, false, None, None, Vec::new(), false, None))
    }

    pub(crate) fn load_interrupted(&self) -> bool {
        self.2.is_some()
    }

    pub(crate) fn interrupted_key(&self) -> Option<&str> {
        self.2
    }

    pub(in crate::project) fn load_embedded_values(
        &mut self,
        reset_malformed: bool,
    ) -> Result<Vec<crate::ConfigSubstitution>, EmbeddedLoadError> {
        let load =
            crate::options::json_deserialize::load_embedded_values(&mut self.0, reset_malformed)?;
        self.2 = load.interrupted_at;
        self.4 = load.type_errors;
        Ok(load.substitutions)
    }
}

// bbs_3mf.cpp:2813–2819: clear corrupt curves before later profiles and overrides merge.
fn sanitize_embedded_curves(curves: &mut RawConfigValue) {
    match curves {
        RawConfigValue::List(slots) => {
            clear_short_curves(slots);
        }
        RawConfigValue::Text(wire) => {
            if let Ok(RawConfigValue::List(mut slots)) = decode(OptionValueKind::Strings, wire)
                && clear_short_curves(&mut slots)
            {
                *curves = RawConfigValue::List(slots);
            }
        }
        _ => {}
    }
}

fn clear_short_curves(slots: &mut [RawConfigValue]) -> bool {
    let mut changed = false;
    for slot in slots {
        if let RawConfigValue::Text(wire) = slot
            && mixed_gradient::invalid_curve(wire)
        {
            wire.clear();
            changed = true;
        }
    }
    changed
}

pub(crate) enum RawValueRef<'a> {
    Borrowed(&'a RawConfigValue),
    Owned(RawConfigValue),
}

impl<'de> IntoDeserializer<'de, serde_json::Error> for &'de RawConfigValue {
    type Deserializer = Self;

    fn into_deserializer(self) -> Self {
        self
    }
}

impl<'de> IntoDeserializer<'de, serde_json::Error> for RawValueRef<'de> {
    type Deserializer = Self;

    fn into_deserializer(self) -> Self {
        self
    }
}

impl<'de> IntoDeserializer<'de, serde_json::Error> for RawConfigValue {
    type Deserializer = Self;

    fn into_deserializer(self) -> Self {
        self
    }
}

impl<'de> Deserializer<'de> for &'de RawConfigValue {
    type Error = serde_json::Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self {
            RawConfigValue::Text(value) => visitor.visit_borrowed_str(value),
            RawConfigValue::Number(value) => {
                if let Some(value) = value.as_u64() {
                    visitor.visit_u64(value)
                } else if let Some(value) = value.as_i64() {
                    visitor.visit_i64(value)
                } else if let Some(value) = value.as_f64() {
                    visitor.visit_f64(value)
                } else {
                    value.clone().deserialize_any(visitor)
                }
            }
            RawConfigValue::Flag(value) => visitor.visit_bool(*value),
            RawConfigValue::List(values) => {
                SeqDeserializer::new(values.iter()).deserialize_any(visitor)
            }
            RawConfigValue::Object(values) => MapDeserializer::new(
                values
                    .iter()
                    .map(|(key, value)| (BorrowedStrDeserializer::new(key.as_str()), value)),
            )
            .deserialize_any(visitor),
            RawConfigValue::Null => visitor.visit_unit(),
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self {
            RawConfigValue::Null => visitor.visit_none(),
            value => visitor.visit_some(value),
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        name: &'static str,
        variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        match self {
            RawConfigValue::Text(value) => {
                visitor.visit_enum(BorrowedStrDeserializer::new(value.as_str()))
            }
            RawConfigValue::Object(values) => MapAccessDeserializer::new(MapDeserializer::new(
                values
                    .iter()
                    .map(|(key, value)| (BorrowedStrDeserializer::new(key.as_str()), value)),
            ))
            .deserialize_enum(name, variants, visitor),
            value => value.deserialize_any(visitor),
        }
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf unit unit_struct seq tuple tuple_struct map struct
        identifier ignored_any
    }
}

impl<'de> Deserializer<'de> for RawValueRef<'de> {
    type Error = serde_json::Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self {
            Self::Borrowed(value) => value.deserialize_any(visitor),
            Self::Owned(value) => value.deserialize_any(visitor),
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self {
            Self::Borrowed(value) => value.deserialize_option(visitor),
            Self::Owned(value) => value.deserialize_option(visitor),
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        name: &'static str,
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        match self {
            Self::Borrowed(value) => value.deserialize_newtype_struct(name, visitor),
            Self::Owned(value) => value.deserialize_newtype_struct(name, visitor),
        }
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        name: &'static str,
        variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        match self {
            Self::Borrowed(value) => value.deserialize_enum(name, variants, visitor),
            Self::Owned(value) => value.deserialize_enum(name, variants, visitor),
        }
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf unit unit_struct seq tuple tuple_struct map struct
        identifier ignored_any
    }
}

impl<'de> Deserializer<'de> for RawConfigValue {
    type Error = serde_json::Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self {
            Self::Text(value) => visitor.visit_string(value),
            Self::Number(value) => value.deserialize_any(visitor),
            Self::Flag(value) => visitor.visit_bool(value),
            Self::List(values) => SeqDeserializer::new(values.into_iter()).deserialize_any(visitor),
            Self::Object(values) => {
                MapDeserializer::new(values.into_iter()).deserialize_any(visitor)
            }
            Self::Null => visitor.visit_unit(),
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self {
            Self::Null => visitor.visit_none(),
            value => visitor.visit_some(value),
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        name: &'static str,
        variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        match self {
            Self::Text(value) => visitor.visit_enum(value.into_deserializer()),
            Self::Object(values) => serde::de::value::MapAccessDeserializer::new(
                MapDeserializer::new(values.into_iter()),
            )
            .deserialize_enum(name, variants, visitor),
            value => value.deserialize_any(visitor),
        }
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string
        bytes byte_buf unit unit_struct seq tuple tuple_struct map struct
        identifier ignored_any
    }
}
