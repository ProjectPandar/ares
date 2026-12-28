//! nlohmann::json 3.10.4-compatible stream parser and conversions.
//!
//! Upstream reads CLI JSON files with `json >> j`, whose lexer skips a UTF-8
//! BOM, stops after the first complete value, and reports errors with
//! nlohmann's exact `json.exception.*` diagnostics. This module ports the
//! lexer and parser state rules needed by those call sites.

mod lexer;
mod messages;
mod parser;
mod token;

use std::collections::BTreeMap;
use std::fmt;

use lexer::Lexer;
use messages::control_character_message;
pub(crate) use token::Token;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    UInt(u64),
    Int(i64),
    Float(f64),
    String(String),
    Array(Vec<Value>),
    Object(BTreeMap<String, Value>),
}

impl Drop for Value {
    fn drop(&mut self) {
        let mut stack = Vec::new();
        match self {
            Self::Array(items) => stack.append(&mut std::mem::take(items)),
            Self::Object(map) => stack.extend(std::mem::take(map).into_values()),
            _ => return,
        }
        while let Some(mut value) = stack.pop() {
            match &mut value {
                Self::Array(items) => stack.append(&mut std::mem::take(items)),
                Self::Object(map) => stack.extend(std::mem::take(map).into_values()),
                _ => {}
            }
        }
    }
}

impl Value {
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Bool(_) => "boolean",
            Self::String(_) => "string",
            Self::Array(_) => "array",
            Self::Object(_) => "object",
            Self::UInt(_) | Self::Int(_) | Self::Float(_) => "number",
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    pub fn as_object(&self) -> Option<&BTreeMap<String, Value>> {
        match self {
            Self::Object(map) => Some(map),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.as_object()?.get(key)
    }

    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::UInt(value) => Some(*value as i64),
            Self::Int(value) => Some(*value),
            Self::Float(value) => Some(*value as i64),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::UInt(value) => Some(*value as f64),
            Self::Int(value) => Some(*value as f64),
            Self::Float(value) => Some(*value),
            _ => None,
        }
    }

    pub fn take_object(&mut self) -> Option<BTreeMap<String, Value>> {
        if let Self::Object(map) = self {
            Some(std::mem::take(map))
        } else {
            None
        }
    }

    pub fn get_array(&self) -> Result<&[Value], Error> {
        match self {
            Self::Array(items) => Ok(items),
            _ => Err(Error::type_must_be("array", self)),
        }
    }

    /// `nlohmann::json::at(const char*)`: type_error.304 / out_of_range.403.
    pub fn at_key(&self, key: &str) -> Result<&Value, Error> {
        let Self::Object(map) = self else {
            return Err(Error::new(format!(
                "[json.exception.type_error.304] cannot use at() with {}",
                self.type_name()
            )));
        };
        map.get(key).ok_or_else(|| {
            Error::new(format!(
                "[json.exception.out_of_range.403] key '{key}' not found"
            ))
        })
    }

    /// `get_to(std::string&)`: type_error.302.
    pub fn get_string(&self) -> Result<String, Error> {
        match self {
            Self::String(value) => Ok(value.clone()),
            _ => Err(Error::type_must_be("string", self)),
        }
    }

    /// `get_to(T)` for arithmetic `T`: type_error.302, C++ static_cast semantics.
    pub fn get_f64(&self) -> Result<f64, Error> {
        self.as_f64()
            .ok_or_else(|| Error::type_must_be("number", self))
    }

    pub fn get_i32(&self) -> Result<i32, Error> {
        match self {
            Self::UInt(value) => Ok(*value as i32),
            Self::Int(value) => Ok(*value as i32),
            Self::Float(value) => Ok(*value as i32),
            _ => Err(Error::type_must_be("number", self)),
        }
    }

    pub fn contains(&self, key: &str) -> bool {
        self.as_object().is_some_and(|map| map.contains_key(key))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(String);

impl Error {
    pub(crate) fn new(message: String) -> Self {
        Self(message)
    }

    fn type_must_be(expected: &str, value: &Value) -> Self {
        Self(format!(
            "[json.exception.type_error.302] type must be {expected}, but is {}",
            value.type_name()
        ))
    }

    pub fn message(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// Converts a shared parsed value into the serde value used by existing
/// profile/project decoders. Nesting stops at a bounded depth so deeply nested
/// accepted values cannot overflow recursive drop of the serde value.
pub fn serde_value(value: &Value) -> serde_json::Value {
    use serde_json::Value as Json;
    fn convert(value: &Value, depth: usize) -> Json {
        match value {
            Value::Null => Json::Null,
            Value::Bool(flag) => Json::Bool(*flag),
            Value::UInt(number) => Json::Number((*number).into()),
            Value::Int(number) => Json::Number((*number).into()),
            Value::Float(number) => {
                Json::Number(serde_json::Number::from_f64(*number).expect("finite float"))
            }
            Value::String(text) => Json::String(text.clone()),
            Value::Array(items) if depth < 96 => {
                Json::Array(items.iter().map(|item| convert(item, depth + 1)).collect())
            }
            Value::Object(fields) if depth < 96 => Json::Object(
                fields
                    .iter()
                    .map(|(key, value)| (key.clone(), convert(value, depth + 1)))
                    .collect(),
            ),
            Value::Array(_) | Value::Object(_) => Json::Null,
        }
    }
    convert(value, 0)
}

/// Parses one stream value and converts it to serde JSON shape.
pub fn parse_to_serde(bytes: &[u8]) -> Result<serde_json::Value, Error> {
    parse_stream(bytes).map(|value| serde_value(&value))
}

/// Fast serde parse for stock files, with the nlohmann stream reader as the
/// fallback (BOM, trailing bytes, deep nesting, stream-only forms).
pub fn parse_prefer_serde<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, String> {
    if let Ok(value) = serde_json::from_slice::<T>(bytes) {
        return Ok(value);
    }
    let value = parse_to_serde(bytes).map_err(|error| error.to_string())?;
    serde_json::from_value(value).map_err(|error| error.to_string())
}

/// `istream >> json`: skip a UTF-8 BOM, parse one value, ignore trailing bytes.
pub fn parse_stream(bytes: &[u8]) -> Result<Value, Error> {
    let mut lexer = Lexer::new(bytes);
    parser::parse(&mut lexer, false)
}

/// Pretty-prints JSON with nlohmann `dump(2, ' ', false)` float text.
pub fn write_pretty<W: ?Sized + std::io::Write, T: serde::Serialize>(
    writer: &mut W,
    value: &T,
) -> Result<(), serde_json::Error> {
    crate::project::json_float::write_pretty(writer, value)
}

fn is_digit(value: i32) -> bool {
    matches!(value, 0x30..=0x39)
}
