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

    pub fn get_array(&self) -> Result<&[Value], Error> {
        match self {
            Self::Array(items) => Ok(items),
            _ => Err(Error::type_must_be("array", self)),
        }
    }

    pub fn get_object(&self) -> Result<&BTreeMap<String, Value>, Error> {
        match self {
            Self::Object(map) => Ok(map),
            _ => Err(Error::type_must_be("object", self)),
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

    /// `nlohmann::json::at(size_type)`: type_error.304 / out_of_range.401.
    pub fn at_index(&self, index: usize) -> Result<&Value, Error> {
        let Self::Array(items) = self else {
            return Err(Error::new(format!(
                "[json.exception.type_error.304] cannot use at() with {}",
                self.type_name()
            )));
        };
        items.get(index).ok_or_else(|| {
            Error::new(format!(
                "[json.exception.out_of_range.401] array index {index} is out of range"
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

    /// `get_to(bool&)`: type_error.302.
    pub fn get_bool(&self) -> Result<bool, Error> {
        match self {
            Self::Bool(value) => Ok(*value),
            _ => Err(Error::type_must_be("boolean", self)),
        }
    }

    /// `get_to(T)` for arithmetic `T`: type_error.302, C++ static_cast semantics.
    pub fn get_f64(&self) -> Result<f64, Error> {
        self.as_f64()
            .ok_or_else(|| Error::type_must_be("number", self))
    }

    pub fn get_f32(&self) -> Result<f32, Error> {
        Ok(self.get_f64()? as f32)
    }

    pub fn get_i64(&self) -> Result<i64, Error> {
        match self {
            Self::UInt(value) => Ok(*value as i64),
            Self::Int(value) => Ok(*value),
            Self::Float(value) => Ok(*value as i64),
            _ => Err(Error::type_must_be("number", self)),
        }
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

    /// Non-const `operator[]` used on the mutable root/plate JSON values:
    /// missing keys yield null, null converts to an object, other types throw
    /// type_error.305.
    pub fn index_mut_key(&mut self, key: &str) -> Result<&Value, Error> {
        if self.is_null() {
            *self = Self::Object(BTreeMap::new());
        }
        let Self::Object(map) = self else {
            return Err(Error::new(format!(
                "[json.exception.type_error.305] cannot use operator[] with a string argument with {}",
                self.type_name()
            )));
        };
        Ok(map.entry(key.to_owned()).or_insert(Self::Null))
    }

    /// Non-const `operator[]` with a numeric argument (null becomes array).
    pub fn index_mut_index(&mut self, index: usize) -> Result<&Value, Error> {
        if self.is_null() {
            *self = Self::Array(Vec::new());
        }
        let Self::Array(items) = self else {
            return Err(Error::new(format!(
                "[json.exception.type_error.305] cannot use operator[] with a numeric argument with {}",
                self.type_name()
            )));
        };
        if index >= items.len() {
            items.resize(index + 1, Self::Null);
        }
        Ok(&items[index])
    }

    /// Const `operator[]` with a string argument: type_error.305.
    pub fn key(&self, key: &str) -> Result<&Value, Error> {
        let Self::Object(map) = self else {
            return Err(Error::new(format!(
                "[json.exception.type_error.305] cannot use operator[] with a string argument with {}",
                self.type_name()
            )));
        };
        map.get(key).ok_or_else(|| {
            Error::new(format!(
                "[json.exception.out_of_range.403] key '{key}' not found"
            ))
        })
    }

    /// Const `operator[]` with a numeric argument: type_error.305.
    pub fn index(&self, index: usize) -> Result<&Value, Error> {
        let Self::Array(items) = self else {
            return Err(Error::new(format!(
                "[json.exception.type_error.305] cannot use operator[] with a numeric argument with {}",
                self.type_name()
            )));
        };
        items.get(index).ok_or_else(|| {
            Error::new(format!(
                "[json.exception.out_of_range.401] array index {index} is out of range"
            ))
        })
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

/// `istream >> json`: skip a UTF-8 BOM, parse one value, ignore trailing bytes.
pub fn parse_stream(bytes: &[u8]) -> Result<Value, Error> {
    let mut lexer = Lexer::new(bytes);
    parser::parse(&mut lexer, false)
}

/// `json::parse(string)`: as `parse_stream`, but trailing non-EOF is an error.
pub fn parse_strict(bytes: &[u8]) -> Result<Value, Error> {
    let mut lexer = Lexer::new(bytes);
    parser::parse(&mut lexer, true)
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
