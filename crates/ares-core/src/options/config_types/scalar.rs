use std::fmt;

use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error, SeqAccess, Visitor},
};

use crate::options::decode::cxx_float_prefix_c_locale;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrcaFloat(pub f64);

impl Serialize for OrcaFloat {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if !self.0.is_finite() {
            return Err(serde::ser::Error::custom(
                "Orca numeric value must be finite",
            ));
        }
        serializer.serialize_str(&format_number(self.0))
    }
}

impl<'de> Deserialize<'de> for OrcaFloat {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct FloatVisitor;

        impl<'de> Visitor<'de> for FloatVisitor {
            type Value = OrcaFloat;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a finite Orca float")
            }

            fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E>
            where
                E: Error,
            {
                finite(value).map(OrcaFloat).map_err(E::custom)
            }

            fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
            where
                E: Error,
            {
                self.visit_f64(value as f64)
            }

            fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
            where
                E: Error,
            {
                self.visit_f64(value as f64)
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: Error,
            {
                let (value, result) = cxx_float_prefix_c_locale(value);
                result.map_err(|_| E::custom("invalid Orca float"))?;
                self.visit_f64(value)
            }

            // Orca's scalar `ConfigOptionFloat::deserialize` tolerates a
            // single-element array (`["0.9"]`) by unwrapping the first
            // element; projects written by the GUI store some scalar keys
            // as one-element lists.
            fn visit_seq<A>(self, mut sequence: A) -> Result<Self::Value, A::Error>
            where
                A: SeqAccess<'de>,
            {
                let first = sequence
                    .next_element::<OrcaFloat>()?
                    .ok_or_else(|| A::Error::custom("expected a finite Orca float"))?;
                // Orca's `ConfigOptionFloat` keeps element 0 and ignores any
                // trailing entries in a scalar-as-array project value.
                drain_sequence(&mut sequence)?;
                Ok(first)
            }
        }

        deserializer.deserialize_any(FloatVisitor)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Millimeters(pub f64);

impl Serialize for Millimeters {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if !self.0.is_finite() {
            return Err(serde::ser::Error::custom(
                "Orca numeric value must be finite",
            ));
        }
        OrcaFloat(self.0).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Millimeters {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        OrcaFloat::deserialize(deserializer).map(|value| Self(value.0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Percent(pub f64);

impl Serialize for Percent {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if !self.0.is_finite() {
            return Err(serde::ser::Error::custom(
                "Orca numeric value must be finite",
            ));
        }
        serializer.serialize_str(&format!("{}%", format_number(self.0)))
    }
}

impl<'de> Deserialize<'de> for Percent {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct PercentVisitor;

        impl<'de> Visitor<'de> for PercentVisitor {
            type Value = Percent;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a finite Orca percentage")
            }

            fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E>
            where
                E: Error,
            {
                finite(value).map(Percent).map_err(E::custom)
            }

            fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
            where
                E: Error,
            {
                self.visit_f64(value as f64)
            }

            fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
            where
                E: Error,
            {
                self.visit_f64(value as f64)
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: Error,
            {
                let (value, result) = cxx_float_prefix_c_locale(value);
                result.map_err(|_| E::custom("invalid Orca percentage"))?;
                self.visit_f64(value)
            }

            fn visit_seq<A>(self, mut sequence: A) -> Result<Self::Value, A::Error>
            where
                A: SeqAccess<'de>,
            {
                let first = sequence
                    .next_element::<Percent>()?
                    .ok_or_else(|| A::Error::custom("expected a finite Orca percentage"))?;
                drain_sequence(&mut sequence)?;
                Ok(first)
            }
        }

        deserializer.deserialize_any(PercentVisitor)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FloatOrPercent {
    Float(f64),
    Percent(Percent),
}

impl Default for FloatOrPercent {
    fn default() -> Self {
        Self::Float(0.0)
    }
}

impl FloatOrPercent {
    /// `ConfigOptionFloatOrPercent::get_abs_value`: percentage of `ratio_over` or the millimetre value.
    pub(crate) fn absolute_value(self, ratio_over: f64) -> f64 {
        match self {
            Self::Float(value) => value,
            Self::Percent(percent) => ratio_over * percent.0 / 100.0,
        }
    }

    pub(crate) fn is_non_positive(self) -> bool {
        match self {
            Self::Float(value) => value <= 0.0,
            Self::Percent(value) => value.0 <= 0.0,
        }
    }
}

impl Serialize for FloatOrPercent {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::Float(value) => OrcaFloat(*value).serialize(serializer),
            Self::Percent(value) => value.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for FloatOrPercent {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct UnionVisitor;

        impl<'de> Visitor<'de> for UnionVisitor {
            type Value = FloatOrPercent;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a finite float or percentage")
            }

            fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E>
            where
                E: Error,
            {
                finite(value).map(FloatOrPercent::Float).map_err(E::custom)
            }

            fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E>
            where
                E: Error,
            {
                self.visit_f64(value as f64)
            }

            fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E>
            where
                E: Error,
            {
                self.visit_f64(value as f64)
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: Error,
            {
                parse_float_or_percent(value)
            }

            fn visit_seq<A>(self, mut sequence: A) -> Result<Self::Value, A::Error>
            where
                A: SeqAccess<'de>,
            {
                let first = sequence
                    .next_element::<FloatOrPercent>()?
                    .ok_or_else(|| A::Error::custom("expected a finite float or percentage"))?;
                drain_sequence(&mut sequence)?;
                Ok(first)
            }
        }

        deserializer.deserialize_any(UnionVisitor)
    }
}

pub(super) fn drain_sequence<'de, A>(sequence: &mut A) -> Result<(), A::Error>
where
    A: SeqAccess<'de>,
{
    while sequence.next_element::<serde::de::IgnoredAny>()?.is_some() {}
    Ok(())
}

fn parse_float_or_percent<E>(value: &str) -> Result<FloatOrPercent, E>
where
    E: Error,
{
    let is_percent = value.contains('%');
    let (value, result) = cxx_float_prefix_c_locale(value);
    result.map_err(|_| E::custom("invalid Orca float or percentage"))?;
    if is_percent {
        Ok(FloatOrPercent::Percent(Percent(value)))
    } else {
        Ok(FloatOrPercent::Float(value))
    }
}

fn finite(value: f64) -> Result<f64, &'static str> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err("Orca numeric value must be finite")
    }
}

pub(crate) fn format_number(value: f64) -> String {
    format_number_precision(value, 6)
}

pub(crate) fn nonfinite_number(value: f64) -> Option<&'static str> {
    if value.is_nan() {
        return Some(if value.is_sign_negative() {
            "-nan"
        } else {
            "nan"
        });
    }
    if value.is_infinite() {
        return Some(if value.is_sign_negative() {
            "-inf"
        } else {
            "inf"
        });
    }
    None
}

pub(crate) fn format_number_precision(value: f64, digits: usize) -> String {
    if let Some(text) = nonfinite_number(value) {
        return text.to_owned();
    }
    if value == 0.0 {
        return if value.is_sign_negative() {
            "-0".to_owned()
        } else {
            "0".to_owned()
        };
    }
    let mantissa_decimals = digits - 1;
    let scientific = format!("{value:.mantissa_decimals$e}");
    let (mantissa, raw_exponent) = scientific.split_once('e').unwrap();
    let exponent = raw_exponent.parse::<i32>().unwrap();
    if !(-4..digits as i32).contains(&exponent) {
        let mut mantissa = mantissa.to_owned();
        trim_fraction(&mut mantissa);
        format!("{mantissa}e{exponent:+03}")
    } else {
        let decimals = (mantissa_decimals as i32 - exponent).max(0) as usize;
        let mut output = format!("{value:.decimals$}");
        trim_fraction(&mut output);
        output
    }
}

fn trim_fraction(value: &mut String) {
    if value.contains('.') {
        while value.ends_with('0') {
            value.pop();
        }
        if value.ends_with('.') {
            value.pop();
        }
    }
}
