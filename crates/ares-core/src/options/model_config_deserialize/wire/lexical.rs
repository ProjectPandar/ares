use std::fmt;

use super::super::super::{
    FloatOrPercent, Nullable, OrcaBool, OrcaBools, OrcaFloat, OrcaFloats, OrcaInt, OrcaInts,
    OrcaPercents, OrcaString, OrcaStrings, Percent, Point2d, Point2dGroups, Point2dList,
    decode::{FloatPrefixError, cxx_float_prefix_c_locale},
};
use super::{OptionValueKind, decode_scalar_string, deserialize_scalar, deserialize_sequence};

pub(crate) enum LexicalError {
    ScalarOverflow,
    Invalid(String),
}

impl fmt::Display for LexicalError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ScalarOverflow => "Orca scalar numeric prefix overflows",
            Self::Invalid(message) => message,
        })
    }
}

fn validate_float_prefix(value: &str, message: &str) -> Result<(), LexicalError> {
    cxx_float_prefix_c_locale(value)
        .1
        .map_err(|error| match error {
            FloatPrefixError::Overflow => LexicalError::ScalarOverflow,
            FloatPrefixError::Malformed => LexicalError::Invalid(message.to_owned()),
        })
}

pub(crate) fn validate_lexical(kind: OptionValueKind, value: &str) -> Result<(), LexicalError> {
    match kind {
        OptionValueKind::Float => return validate_float_prefix(value, "invalid Orca float"),
        OptionValueKind::FloatOrPercent => {
            return validate_float_prefix(value, "invalid Orca float or percentage");
        }
        OptionValueKind::Percent => {
            return validate_float_prefix(value, "invalid Orca percentage");
        }
        OptionValueKind::Percents => deserialize_sequence::<OrcaPercents>(kind, value),
        OptionValueKind::PercentsNullable => {
            deserialize_sequence::<Vec<Nullable<Percent>>>(kind, value)
        }
        OptionValueKind::Int => deserialize_scalar::<OrcaInt>(value),
        OptionValueKind::Bool => deserialize_scalar::<OrcaBool>(value),
        OptionValueKind::Bools => deserialize_sequence::<OrcaBools>(kind, value),
        OptionValueKind::BoolsNullable => {
            deserialize_sequence::<Vec<Nullable<OrcaBool>>>(kind, value)
        }
        OptionValueKind::Enum => Ok(()),
        OptionValueKind::Enums => Ok(()),
        OptionValueKind::EnumsNullable => Ok(()),
        OptionValueKind::Floats => deserialize_sequence::<OrcaFloats>(kind, value),
        OptionValueKind::FloatsOrPercents => {
            deserialize_sequence::<Vec<FloatOrPercent>>(kind, value)
        }
        OptionValueKind::FloatsNullable => {
            deserialize_sequence::<Vec<Nullable<OrcaFloat>>>(kind, value)
        }
        OptionValueKind::IntsNullable => {
            deserialize_sequence::<Vec<Nullable<OrcaInt>>>(kind, value)
        }
        OptionValueKind::Ints => deserialize_sequence::<OrcaInts>(kind, value),
        OptionValueKind::Strings => deserialize_sequence::<OrcaStrings>(kind, value),
        OptionValueKind::String => decode_scalar_string(value)
            .and_then(|decoded| deserialize_scalar::<OrcaString>(&decoded)),
        OptionValueKind::Point => deserialize_scalar::<Point2d>(value),
        OptionValueKind::Points => deserialize_sequence::<Point2dList>(kind, value),
        OptionValueKind::PointsGroups => deserialize_sequence::<Point2dGroups>(kind, value),
    }
    .map_err(LexicalError::Invalid)
}
