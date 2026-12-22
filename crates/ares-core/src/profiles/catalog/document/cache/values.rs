use std::collections::BTreeMap;

use crate::{SliceError, project::raw_settings::RawConfigValue};

use super::{Dictionary, Reader, invalid};

const CO_FLOAT: u16 = 1;
const CO_FLOATS: u16 = 0x4001;
const CO_INT: u16 = 2;
const CO_INTS: u16 = 0x4002;
const CO_STRING: u16 = 3;
const CO_STRINGS: u16 = 0x4003;
const CO_PERCENT: u16 = 4;
const CO_PERCENTS: u16 = 0x4004;
const CO_FLOAT_OR_PERCENT: u16 = 5;
const CO_FLOATS_OR_PERCENTS: u16 = 0x4005;
const CO_POINT: u16 = 6;
const CO_POINTS: u16 = 0x4006;
const CO_POINT3: u16 = 7;
const CO_BOOL: u16 = 8;
const CO_BOOLS: u16 = 0x4008;
const CO_ENUM: u16 = 9;
const CO_ENUMS: u16 = 0x4009;
const CO_POINTS_GROUPS: u16 = 0x400a;
const CO_INTS_GROUPS: u16 = 0x400b;

pub(super) fn decode_config(
    r: &mut Reader,
    dict: &Dictionary,
) -> Result<BTreeMap<String, RawConfigValue>, SliceError> {
    let count = r.u32()? as usize;
    if count > r.remaining() {
        return Err(invalid("preset cache option count out of bounds"));
    }
    let mut fields = BTreeMap::new();
    for _ in 0..count {
        let index = usize::from(r.u16()?);
        let key = dict
            .keys
            .get(index)
            .ok_or_else(|| invalid("preset cache option index out of bounds"))?;
        let type_code = dict
            .types
            .get(index)
            .copied()
            .ok_or_else(|| invalid("preset cache option type is missing"))?;
        fields.insert(key.clone(), decode_value(r, type_code, &dict.enums)?);
    }
    Ok(fields)
}

fn decode_value(
    r: &mut Reader,
    type_code: u16,
    enums: &[String],
) -> Result<RawConfigValue, SliceError> {
    use RawConfigValue::{List, Text};
    Ok(match type_code {
        CO_FLOAT => Text(float_text(r.f64()?)),
        CO_FLOATS => List(
            r.vector(|r| r.f64().map(float_text))?
                .into_iter()
                .map(Text)
                .collect(),
        ),
        CO_INT => Text(r.i32()?.to_string()),
        CO_INTS => List(
            r.vector(|r| r.i32().map(int_text))?
                .into_iter()
                .map(Text)
                .collect(),
        ),
        CO_STRING => Text(r.string()?),
        CO_STRINGS => List(r.vector(|r| r.string())?.into_iter().map(Text).collect()),
        CO_PERCENT => Text(percent_text(r.f64()?)),
        CO_PERCENTS => List(
            r.vector(|r| r.f64().map(percent_text))?
                .into_iter()
                .map(Text)
                .collect(),
        ),
        CO_FLOAT_OR_PERCENT => {
            let value = r.f64()?;
            let percent = r.boolean()?;
            Text(flexible_text(value, percent))
        }
        CO_FLOATS_OR_PERCENTS => List(
            r.vector(|r| {
                let value = r.f64()?;
                let percent = r.boolean()?;
                Ok(flexible_text(value, percent))
            })?
            .into_iter()
            .map(Text)
            .collect(),
        ),
        CO_POINT => {
            let x = r.f64()?;
            let y = r.f64()?;
            Text(format!("{},{}", float_text(x), float_text(y)))
        }
        CO_POINTS => List(
            r.vector(|r| {
                let x = r.f64()?;
                let y = r.f64()?;
                Ok(format!("{}x{}", float_text(x), float_text(y)))
            })?
            .into_iter()
            .map(Text)
            .collect(),
        ),
        CO_POINT3 => {
            let x = r.f64()?;
            let y = r.f64()?;
            let z = r.f64()?;
            Text(format!(
                "{},{},{}",
                float_text(x),
                float_text(y),
                float_text(z)
            ))
        }
        CO_BOOL => Text(if r.boolean()? { "1" } else { "0" }.to_owned()),
        CO_BOOLS => List(
            r.vector(|r| r.u8().map(bool_text))?
                .into_iter()
                .map(Text)
                .collect(),
        ),
        CO_ENUM => {
            let values = enum_values(r, enums)?;
            if values.len() != 1 {
                return Err(invalid("preset cache scalar enum does not carry one value"));
            }
            Text(values.into_iter().next().unwrap())
        }
        CO_ENUMS => List(enum_values(r, enums)?.into_iter().map(Text).collect()),
        CO_POINTS_GROUPS => List(
            r.vector(|r| {
                let group = r.vector(|r| {
                    let x = r.f64()?;
                    let y = r.f64()?;
                    Ok(format!("{}x{}", float_text(x), float_text(y)))
                })?;
                Ok(group.join(","))
            })?
            .into_iter()
            .map(Text)
            .collect(),
        ),
        CO_INTS_GROUPS => List(
            r.vector(|r| {
                let group = r.vector(|r| r.i32())?;
                Ok(group
                    .into_iter()
                    .map(|value| value.to_string())
                    .collect::<Vec<_>>()
                    .join(","))
            })?
            .into_iter()
            .map(Text)
            .collect(),
        ),
        _ => {
            return Err(invalid(format!(
                "unsupported preset cache option type {type_code}"
            )));
        }
    })
}

fn enum_values(r: &mut Reader, enums: &[String]) -> Result<Vec<String>, SliceError> {
    let count = r.u32()? as usize;
    if count > r.remaining() {
        return Err(invalid("preset cache enum count out of bounds"));
    }
    let mut values = Vec::with_capacity(count.min(1024));
    for _ in 0..count {
        let index = usize::from(r.u16()?);
        if index == 0 {
            let raw = r.i32()?;
            values.push(if raw == i32::MAX {
                "nil".to_owned()
            } else {
                raw.to_string()
            });
        } else {
            let name = enums
                .get(index)
                .ok_or_else(|| invalid("preset cache enum index out of bounds"))?;
            values.push(name.clone());
        }
    }
    Ok(values)
}

fn float_text(value: f64) -> String {
    if value.is_nan() {
        "nil".to_owned()
    } else {
        value.to_string()
    }
}

fn int_text(value: i32) -> String {
    if value == i32::MAX {
        "nil".to_owned()
    } else {
        value.to_string()
    }
}

fn bool_text(value: u8) -> String {
    match value {
        0 => "0".to_owned(),
        255 => "nil".to_owned(),
        _ => "1".to_owned(),
    }
}

fn percent_text(value: f64) -> String {
    if value.is_nan() {
        "nil".to_owned()
    } else {
        format!("{}%", float_text(value))
    }
}

fn flexible_text(value: f64, percent: bool) -> String {
    if value.is_nan() {
        "nil".to_owned()
    } else if percent {
        format!("{}%", float_text(value))
    } else {
        float_text(value)
    }
}
