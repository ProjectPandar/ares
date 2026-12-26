#![cfg_attr(not(test), allow(dead_code))]

use crate::options::{OrcaFloatOrPercentsNullable, OrcaPercentsNullable};

use serde::{
    Deserialize,
    de::value::{BorrowedStrDeserializer, Error as ValueError},
};

use super::super::{
    FloatOrPercent, OrcaBool, OrcaBoolsNullable, OrcaFloat, OrcaFloatsNullable, OrcaInt, OrcaInts,
    OrcaString, OrcaStrings, Percent, ProcessAdaptiveInfillGradient, ProcessAdaptiveInfillMode,
    ProcessCounterboreHoleBridging, ProcessEnsureVerticalShellThickness, ProcessFuzzySkinMode,
    ProcessFuzzySkinType, ProcessInfillPattern, ProcessIroningType, ProcessNoiseType,
    ProcessSeamScarfType, ProcessSurfaceFillOrder, ProcessTopSurfaceExpansionDirection,
    ProcessWallDirection, ProcessWallSequence,
};

pub(super) trait RegionMetadataCodec: Sized {
    fn deserialize_metadata(value: &str) -> Result<Self, String>;
}

macro_rules! lexical_codecs {
    ($($ty:ty),+ $(,)?) => {
        $(
            impl RegionMetadataCodec for $ty {
                fn deserialize_metadata(value: &str) -> Result<Self, String> {
                    Self::deserialize(BorrowedStrDeserializer::<ValueError>::new(value))
                        .map_err(|error| error.to_string())
                }
            }
        )+
    };
}

lexical_codecs!(
    FloatOrPercent,
    OrcaBool,
    OrcaFloat,
    OrcaInt,
    Percent,
    ProcessAdaptiveInfillGradient,
    ProcessAdaptiveInfillMode,
    crate::ProcessCenterOfSurfacePattern,
    ProcessCounterboreHoleBridging,
    ProcessEnsureVerticalShellThickness,
    ProcessFuzzySkinMode,
    ProcessFuzzySkinType,
    ProcessInfillPattern,
    ProcessIroningType,
    ProcessNoiseType,
    ProcessSeamScarfType,
    ProcessSurfaceFillOrder,
    ProcessTopSurfaceExpansionDirection,
    ProcessWallDirection,
    ProcessWallSequence,
);

macro_rules! nullable_vector_codecs {
    ($($ty:ty => $kind:ident),* $(,)?) => {
        $(impl RegionMetadataCodec for $ty {
            fn deserialize_metadata(value: &str) -> Result<Self, String> {
                let raw = crate::options::json_deserialize::decode(
                    crate::OptionValueKind::$kind, value,
                )?;
                Self::deserialize(raw).map_err(|error| error.to_string())
            }
        })*
    };
}
nullable_vector_codecs!(
    OrcaBoolsNullable => BoolsNullable,
    OrcaFloatsNullable => FloatsNullable,
    OrcaPercentsNullable => PercentsNullable,
    OrcaFloatOrPercentsNullable => FloatsOrPercents,
);

impl RegionMetadataCodec for OrcaInts {
    fn deserialize_metadata(value: &str) -> Result<Self, String> {
        if value.is_empty() {
            return Ok(Self(Vec::new()));
        }
        value
            .split(',')
            .map(|item| {
                OrcaInt::deserialize_metadata(item)
                    .map_err(|error| format!("invalid integer vector element: {error}"))
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Self)
    }
}

impl RegionMetadataCodec for OrcaString {
    fn deserialize_metadata(value: &str) -> Result<Self, String> {
        crate::options::model_config_deserialize::wire::decode_scalar_string(value).map(Self)
    }
}

impl RegionMetadataCodec for OrcaStrings {
    fn deserialize_metadata(value: &str) -> Result<Self, String> {
        unescape_strings_cstyle(value).map(Self)
    }
}

pub(crate) fn unescape_strings_cstyle(value: &str) -> Result<Vec<String>, String> {
    crate::options::model_config_deserialize::wire::decode_string_vector(value)
}
