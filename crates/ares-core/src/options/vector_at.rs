//! Broadcasted per-filament / per-extruder option vector lookups with
//! empty-vector fallbacks (`ConfigOptionVector::get_at`, `Config.hpp:676-682`).

use crate::options::OrcaFloatOrPercentsNullable;
use crate::{FloatOrPercent, Nullable, OrcaBool, OrcaFloat, OrcaInt, Percent};

/// Broadcast `values[index]` -> `values[0]`, returning `None` when empty.
pub(crate) fn opt<T>(values: &[T], index: usize) -> Option<&T> {
    values.get(index).or_else(|| values.first())
}

/// Read a bool option vector at `index`, falling back to `option_definition(key)`.
pub(crate) fn bool_def(values: &[OrcaBool], index: usize, key: &str) -> bool {
    opt(values, index).map_or_else(|| default_bool(key), |value| value.0)
}

/// Read an int option vector at `index`, falling back to `option_definition(key)`.
pub(crate) fn int_def(values: &[OrcaInt], index: usize, key: &str) -> i32 {
    opt(values, index).map_or_else(|| default_int(key), |value| value.0)
}

/// Read a float option vector at `index`, falling back to `option_definition(key)`.
pub(crate) fn float_def(values: &[OrcaFloat], index: usize, key: &str) -> f64 {
    opt(values, index).map_or_else(|| default_float(key), |value| value.0)
}

/// Read a float option vector at `index`, falling back to `default` when empty.
pub(crate) fn float_or(values: &[OrcaFloat], index: usize, default: f64) -> f64 {
    opt(values, index).map_or(default, |value| value.0)
}

/// Read a string option vector at `index`, falling back to `option_definition(key)`.
pub(crate) fn str_def<'a>(values: &'a [String], index: usize, key: &str) -> &'a str {
    opt(values, index).map_or_else(|| default_str(key), String::as_str)
}

/// Read a string option vector at `index`, falling back to `default` when empty.
pub(crate) fn str_or<'a>(values: &'a [String], index: usize, default: &'a str) -> &'a str {
    opt(values, index).map_or(default, String::as_str)
}

pub(crate) fn default_int(key: &str) -> i32 {
    default_str(key)
        .parse()
        .unwrap_or_else(|_| panic!("non-int option default for `{key}`"))
}

pub(crate) fn default_str(key: &str) -> &'static str {
    crate::option_definition(key)
        .unwrap_or_else(|| panic!("missing option definition for `{key}`"))
        .default_value
}

fn default_bool(key: &str) -> bool {
    match default_str(key) {
        "true" | "1" => true,
        "false" | "0" => false,
        other => panic!("non-bool option default `{other}` for `{key}`"),
    }
}

fn default_float(key: &str) -> f64 {
    default_str(key)
        .parse()
        .unwrap_or_else(|_| panic!("non-float option default for `{key}`"))
}

/// Read a nullable float-or-percent vector at `index`, falling back to the
/// registered option default when the vector is empty (`Config.hpp:676-682`,
/// empty CLI vector cleared before its first access).
pub(crate) fn fop_at(
    values: &OrcaFloatOrPercentsNullable,
    index: usize,
    key: &str,
) -> FloatOrPercent {
    match opt(&values.0, index) {
        Some(Nullable::Value(value)) => *value,
        Some(Nullable::Nil) => FloatOrPercent::Float(f64::NAN),
        None => default_float_or_percent(key),
    }
}

/// Like `fop_at`, but preserves `nil`/missing semantics as `None`; an empty
/// vector still reads the registered default.
pub(crate) fn fop_value_at(
    values: &OrcaFloatOrPercentsNullable,
    index: usize,
    key: &str,
) -> Option<FloatOrPercent> {
    if values.0.is_empty() {
        return Some(default_float_or_percent(key));
    }
    values.value_at(index)
}

fn default_float_or_percent(key: &str) -> FloatOrPercent {
    let text = default_str(key);
    let (number, percent) = match text.strip_suffix('%') {
        Some(number) => (number, true),
        None => (text, false),
    };
    let number = number
        .parse::<f64>()
        .unwrap_or_else(|_| panic!("non-float-or-percent option default `{text}` for `{key}`"));
    if percent {
        FloatOrPercent::Percent(Percent(number))
    } else {
        FloatOrPercent::Float(number)
    }
}
