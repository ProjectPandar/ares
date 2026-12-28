use std::fmt;

use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error, SeqAccess, Visitor},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OrcaBool(pub bool);

impl Serialize for OrcaBool {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(if self.0 { "1" } else { "0" })
    }
}

impl<'de> Deserialize<'de> for OrcaBool {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct BoolVisitor;

        impl<'de> Visitor<'de> for BoolVisitor {
            type Value = OrcaBool;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("Orca boolean 0 or 1")
            }

            fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E> {
                Ok(OrcaBool(value))
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: Error,
            {
                match value.split(',').next().unwrap_or_default().trim() {
                    "0" => Ok(OrcaBool(false)),
                    "1" => Ok(OrcaBool(true)),
                    _ => Err(E::custom("expected Orca boolean 0 or 1")),
                }
            }

            fn visit_seq<A>(self, mut sequence: A) -> Result<Self::Value, A::Error>
            where
                A: SeqAccess<'de>,
            {
                let first = sequence
                    .next_element::<OrcaBool>()?
                    .ok_or_else(|| A::Error::custom("expected Orca boolean 0 or 1"))?;
                super::scalar::drain_sequence(&mut sequence)?;
                Ok(first)
            }
        }

        deserializer.deserialize_any(BoolVisitor)
    }
}

macro_rules! integer_type {
    ($name:ident, $inner:ty, $expecting:literal, $parse:path) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub struct $name(pub $inner);

        impl Serialize for $name {
            fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
            where
                S: Serializer,
            {
                serializer.serialize_str(&self.0.to_string())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
            where
                D: Deserializer<'de>,
            {
                struct IntegerVisitor;

                impl<'de> Visitor<'de> for IntegerVisitor {
                    type Value = $name;

                    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                        formatter.write_str($expecting)
                    }

                    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
                    where
                        E: Error,
                    {
                        $parse(value).map($name).map_err(E::custom)
                    }

                    fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
                    where
                        E: Error,
                    {
                        <$inner>::try_from(value)
                            .map($name)
                            .map_err(|_| E::custom($expecting))
                    }

                    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
                    where
                        E: Error,
                    {
                        <$inner>::try_from(value)
                            .map($name)
                            .map_err(|_| E::custom($expecting))
                    }

                    fn visit_seq<A>(self, mut sequence: A) -> Result<Self::Value, A::Error>
                    where
                        A: SeqAccess<'de>,
                    {
                        let first = sequence.next_element::<$name>()?.ok_or_else(|| {
                            A::Error::invalid_type(serde::de::Unexpected::Seq, &self)
                        })?;
                        while sequence.next_element::<serde::de::IgnoredAny>()?.is_some() {}
                        Ok(first)
                    }
                }

                deserializer.deserialize_any(IntegerVisitor)
            }
        }
    };
}

fn parse_orca_int(value: &str) -> Result<i32, String> {
    super::super::decode::cxx_int_prefix(value)
}

fn parse_orca_uint(value: &str) -> Result<u32, String> {
    value
        .trim()
        .parse::<u32>()
        .map_err(|error| error.to_string())
}

integer_type!(OrcaInt, i32, "a signed Orca integer", parse_orca_int);
integer_type!(OrcaUInt, u32, "an unsigned Orca integer", parse_orca_uint);
