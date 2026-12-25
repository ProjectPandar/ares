use std::fmt;

use serde::de::{DeserializeSeed, IgnoredAny};

use super::{ProfileKind, metadata::is_metadata_key};
use crate::{
    SliceError,
    options::{FilamentOptionsBuilder, PrinterOptionsBuilder, ProcessOptionsBuilder},
};

#[derive(Clone, PartialEq)]
pub(in crate::profiles) enum ProfilePayload {
    Machine {
        options: Box<PrinterOptionsBuilder>,
        process: Box<ProcessOptionsBuilder>,
    },
    Process {
        options: Box<ProcessOptionsBuilder>,
        printer: Box<PrinterOptionsBuilder>,
    },
    Filament(Box<FilamentOptionsBuilder>),
}

impl fmt::Debug for ProfilePayload {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Machine { .. } => "Machine(..)",
            Self::Process { .. } => "Process(..)",
            Self::Filament(_) => "Filament(..)",
        })
    }
}

pub(super) fn parse(input: &[u8], kind: ProfileKind) -> Result<ProfilePayload, SliceError> {
    let mut deserializer = serde_json::Deserializer::from_slice(input);
    let payload = PayloadSeed { kind }
        .deserialize(&mut deserializer)
        .map_err(invalid_option)?;
    deserializer.end().map_err(invalid_option)?;
    Ok(payload)
}

fn invalid_option(error: serde_json::Error) -> SliceError {
    let reason = error.to_string();
    SliceError::InvalidPresetFile(crate::PresetFileFailure::PresetOption(
        crate::PresetOptionFailure {
            key: String::new(),
            file: String::new(),
            error: crate::options::LexicalError::Invalid(reason),
        },
    ))
}

struct PayloadSeed {
    kind: ProfileKind,
}

impl<'de> DeserializeSeed<'de> for PayloadSeed {
    type Value = ProfilePayload;

    fn deserialize<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_map(PayloadVisitor {
            builder: match self.kind {
                ProfileKind::Machine => ProfilePayload::Machine {
                    options: Box::default(),
                    process: Box::default(),
                },
                ProfileKind::Process => ProfilePayload::Process {
                    options: Box::default(),
                    printer: Box::default(),
                },
                ProfileKind::Filament => ProfilePayload::Filament(Box::default()),
            },
        })
    }
}

struct PayloadVisitor {
    builder: ProfilePayload,
}

impl<'de> serde::de::Visitor<'de> for PayloadVisitor {
    type Value = ProfilePayload;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an Orca profile option object")
    }

    fn visit_map<A>(mut self, mut map: A) -> Result<Self::Value, A::Error>
    where
        A: serde::de::MapAccess<'de>,
    {
        while let Some(key) = map.next_key::<String>()? {
            if is_metadata_key(&key) {
                map.next_value::<IgnoredAny>()?;
                continue;
            }
            let known = match &mut self.builder {
                ProfilePayload::Machine {
                    options: builder, ..
                } => builder.deserialize_known_field(&key, &mut map)?,
                ProfilePayload::Process {
                    options: builder, ..
                } => builder.deserialize_known_field(&key, &mut map)?,
                ProfilePayload::Filament(builder) => {
                    builder.deserialize_known_field(&key, &mut map)?
                }
            };
            if !known {
                return Err(serde::de::Error::custom(format_args!(
                    "unknown or misplaced profile option {key}"
                )));
            }
        }
        // Config.cpp:1149 converts the authored file before defaults and inheritance.
        if let ProfilePayload::Machine {
            options: builder, ..
        } = &mut self.builder
        {
            builder.normalize_present_thumbnails().map_err(|error| {
                serde::de::Error::custom(format_args!(
                    "profile option thumbnails is invalid: {}",
                    crate::thumbnail_error_string(error)
                ))
            })?;
        }
        Ok(self.builder)
    }
}
