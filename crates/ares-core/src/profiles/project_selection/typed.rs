use serde::Deserialize;

use crate::{OptionValueKind, SliceError};

#[derive(Debug, PartialEq)]
enum Value {
    Number(f64),
    Int(i32),
    Bool(bool),
    Text(String),
    Ratio(Ratio),
    Point([f64; 2]),
    Numbers(Vec<Option<f64>>),
    Ints(Vec<Option<i32>>),
    Bools(Vec<Option<bool>>),
    Texts(Vec<Option<String>>),
    Ratios(Vec<Option<Ratio>>),
    Points(Vec<[f64; 2]>),
    Groups(Vec<Vec<[f64; 2]>>),
}

#[derive(Debug, Deserialize, PartialEq)]
struct Ratio {
    value: f64,
    percent: bool,
}

pub(super) struct Typed {
    kind: OptionValueKind,
    value: Value,
}

fn decode<T: for<'de> Deserialize<'de>>(json: &str) -> Result<T, SliceError> {
    serde_json::from_str(json).map_err(|error| SliceError::InvalidInput(error.to_string()))
}

impl Typed {
    pub(super) fn parse(kind: OptionValueKind, wire: &str) -> Result<Self, SliceError> {
        use OptionValueKind as K;
        let json = crate::decode_config_value(kind, wire).map_err(SliceError::InvalidInput)?;
        let value = match kind {
            K::Float | K::Percent => Value::Number(decode(&json)?),
            K::Int => Value::Int(decode(&json)?),
            K::Bool => Value::Bool(decode(&json)?),
            K::String | K::Enum => Value::Text(decode(&json)?),
            K::FloatOrPercent => Value::Ratio(decode(&json)?),
            K::Point => Value::Point(decode(&json)?),
            K::Floats | K::FloatsNullable | K::Percents | K::PercentsNullable => {
                Value::Numbers(decode(&json)?)
            }
            K::Ints => Value::Ints(decode(&json)?),
            K::IntsNullable => Value::Ints(
                decode::<Vec<Option<i32>>>(&json)?
                    .into_iter()
                    .map(|value| value.filter(|value| *value != i32::MAX))
                    .collect(),
            ),
            K::Bools | K::BoolsNullable => Value::Bools(decode(&json)?),
            K::Strings | K::Enums | K::EnumsNullable => Value::Texts(decode(&json)?),
            K::FloatsOrPercents => Value::Ratios(decode(&json)?),
            K::Points => Value::Points(decode(&json)?),
            K::PointsGroups => Value::Groups(decode(&json)?),
        };
        Ok(Self { kind, value })
    }

    /// `Preset.cpp:4185-4270` `deep_diff` element comparison: returns the
    /// changed `key#idx` entries, or `None` when the option is not a vector.
    pub(super) fn deep_diff(
        &self,
        key: &str,
        reference: &Self,
        strict: bool,
    ) -> Option<Vec<String>> {
        use OptionValueKind as K;
        let nullable = matches!(
            self.kind,
            K::FloatsNullable
                | K::PercentsNullable
                | K::BoolsNullable
                | K::IntsNullable
                | K::EnumsNullable
                | K::FloatsOrPercents
        );
        let entries: Vec<(bool, Option<(bool, bool)>)> = match (&self.value, &reference.value) {
            (Value::Numbers(left), Value::Numbers(right)) => left
                .iter()
                .enumerate()
                .map(|(i, left)| {
                    let nil = left.is_none();
                    (
                        nil,
                        right.get(i).map(|right| {
                            (
                                right.is_none(),
                                match (left, right) {
                                    (Some(l), Some(r)) => approximate(*l, *r),
                                    (None, None) => true,
                                    _ => false,
                                },
                            )
                        }),
                    )
                })
                .collect(),
            (Value::Ratios(left), Value::Ratios(right)) => left
                .iter()
                .enumerate()
                .map(|(i, left)| {
                    let nil = left.is_none();
                    (
                        nil,
                        right.get(i).map(|right| {
                            (
                                right.is_none(),
                                match (left, right) {
                                    (Some(l), Some(r)) => {
                                        l.percent == r.percent && approximate(l.value, r.value)
                                    }
                                    (None, None) => true,
                                    _ => false,
                                },
                            )
                        }),
                    )
                })
                .collect(),
            (Value::Ints(left), Value::Ints(right)) => left
                .iter()
                .enumerate()
                .map(|(i, left)| {
                    (
                        left.is_none(),
                        right.get(i).map(|right| (right.is_none(), left == right)),
                    )
                })
                .collect(),
            (Value::Bools(left), Value::Bools(right)) => left
                .iter()
                .enumerate()
                .map(|(i, left)| {
                    (
                        left.is_none(),
                        right.get(i).map(|right| (right.is_none(), left == right)),
                    )
                })
                .collect(),
            (Value::Texts(left), Value::Texts(right)) => left
                .iter()
                .enumerate()
                .map(|(i, left)| {
                    (
                        left.is_none(),
                        right.get(i).map(|right| (right.is_none(), left == right)),
                    )
                })
                .collect(),
            (Value::Points(left), Value::Points(right)) => left
                .iter()
                .enumerate()
                .map(|(i, left)| {
                    (
                        false,
                        right.get(i).map(|right| {
                            (
                                false,
                                approximate(left[0], right[0]) && approximate(left[1], right[1]),
                            )
                        }),
                    )
                })
                .collect(),
            _ => return None,
        };
        let mut result = Vec::new();
        for (i, (left_nil, right)) in entries.iter().enumerate() {
            let Some((right_nil, same)) = right else {
                result.push(format!("{key}#{i}"));
                continue;
            };
            if *same {
                continue;
            }
            if nullable {
                if *left_nil {
                    if strict && !right_nil {
                        result.push(format!("{key}#{i}"));
                    }
                } else if strict || !right_nil {
                    result.push(format!("{key}#{i}"));
                }
            } else {
                result.push(format!("{key}#{i}"));
            }
        }
        Some(result)
    }

    pub(super) fn same(&self, other: &Self) -> bool {
        if self.kind != other.kind {
            return false;
        }
        match (&self.value, &other.value) {
            (Value::Number(left), Value::Number(right)) => approximate(*left, *right),
            (Value::Ratio(left), Value::Ratio(right)) => {
                left.percent == right.percent && approximate(left.value, right.value)
            }
            (Value::Numbers(left), Value::Numbers(right)) => {
                left.len() == right.len()
                    && left
                        .iter()
                        .zip(right)
                        .all(|(left, right)| match (left, right) {
                            (Some(left), Some(right)) => approximate(*left, *right),
                            (None, None) => true,
                            _ => false,
                        })
            }
            (Value::Ratios(left), Value::Ratios(right)) => {
                left.len() == right.len()
                    && left
                        .iter()
                        .zip(right)
                        .all(|(left, right)| match (left, right) {
                            (Some(left), Some(right)) => {
                                left.percent == right.percent
                                    && approximate(left.value, right.value)
                            }
                            (None, None) => true,
                            _ => false,
                        })
            }
            _ => self.value == other.value,
        }
    }
}

// Config.hpp:834,985-995,1355-1356,1501-1512; libslic3r.h:57,319-323.
fn approximate(left: f64, right: f64) -> bool {
    (left - right).abs() < 1e-4
}
