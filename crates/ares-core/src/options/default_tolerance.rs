//! `PrintApply.cpp:1503-1515,1667-1675`: `Print::apply` starts from the option defaults and copies
//! only what `diff()` reports. Scalar and nullable float options closer than `EPSILON` are equal
//! there (`Config.hpp:62,834,856-862,985-995,1356`), so such a value keeps the default; plain
//! float vectors compare exactly. The exported config shows the given value.

use std::any::Any;

use super::{
    ConfigValueError, FloatOrPercent, Nullable, NullableFloats, OrcaFloat,
    OrcaFloatOrPercentsNullable, OrcaFloatsNullable, Percent, ProjectSettings,
    collect_config_entries,
    config_export::collector::ConfigEntry,
    option_group::{nullable_float_variant_vectors_equal, nullable_percent_variant_vectors_equal},
};

use crate::SliceError;

const EPSILON: f64 = 1e-4;

pub(crate) trait PrintDefaults {
    fn keep_print_defaults(&mut self);
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct GivenValue {
    key: String,
    applied: String,
    given: String,
}

pub(crate) fn keep_print_defaults(
    settings: &mut ProjectSettings,
) -> Result<Vec<GivenValue>, SliceError> {
    let given_settings = settings.clone();
    settings.printer.keep_print_defaults();
    settings.process.keep_print_defaults();
    settings.filament.keep_print_defaults();
    if *settings == given_settings {
        return Ok(Vec::new());
    }
    let invalid = |error: ConfigValueError| SliceError::InvalidInput(error.to_string());
    let given = collect_config_entries(&given_settings).map_err(invalid)?;
    let applied = collect_config_entries(settings).map_err(invalid)?;
    Ok(given
        .into_iter()
        .zip(applied)
        .filter(|(given, applied)| given.token != applied.token)
        .map(|(given, applied)| GivenValue {
            key: given.key,
            applied: applied.token,
            given: given.token,
        })
        .collect())
}

/// A value that a later filament-map refresh replaced is no longer the kept default.
pub(super) fn restore_given(entries: &mut [ConfigEntry], given: &[GivenValue]) {
    for value in given {
        if let Some(entry) = entries
            .iter_mut()
            .find(|entry| entry.key == value.key && entry.token == value.applied)
        {
            entry.token.clone_from(&value.given);
        }
    }
}

pub(super) fn keep<T: Any>(value: &mut T, default: T) {
    if equal(value, &default) {
        *value = default;
    }
}

fn equal(value: &dyn Any, default: &dyn Any) -> bool {
    let approx = |value: f64, default: f64| (value - default).abs() < EPSILON;
    if let Some((value, default)) = both::<OrcaFloat>(value, default) {
        approx(value.0, default.0)
    } else if let Some((value, default)) = both::<Percent>(value, default) {
        approx(value.0, default.0)
    } else if let Some(pair) = both::<FloatOrPercent>(value, default) {
        match pair {
            (FloatOrPercent::Float(value), FloatOrPercent::Float(default)) => {
                approx(*value, *default)
            }
            (FloatOrPercent::Percent(value), FloatOrPercent::Percent(default)) => {
                approx(value.0, default.0)
            }
            (FloatOrPercent::Float(_), FloatOrPercent::Percent(_))
            | (FloatOrPercent::Percent(_), FloatOrPercent::Float(_)) => false,
        }
    } else if let Some((value, default)) = both::<OrcaFloatsNullable>(value, default) {
        value.source_equals(default)
    } else if let Some((value, default)) = both::<OrcaFloatOrPercentsNullable>(value, default) {
        value.source_equals(default)
    } else if let Some((value, default)) = both::<NullableFloats>(value, default) {
        nullable_float_variant_vectors_equal(&value.0, &default.0)
    } else if let Some((value, default)) = both::<Vec<Nullable<OrcaFloat>>>(value, default) {
        nullable_float_variant_vectors_equal(value, default)
    } else if let Some((value, default)) = both::<Vec<Nullable<Percent>>>(value, default) {
        nullable_percent_variant_vectors_equal(value, default)
    } else {
        false
    }
}

fn both<'a, T: 'static>(value: &'a dyn Any, default: &'a dyn Any) -> Option<(&'a T, &'a T)> {
    value.downcast_ref().zip(default.downcast_ref())
}
