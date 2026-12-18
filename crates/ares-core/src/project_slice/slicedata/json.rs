use std::collections::BTreeMap;

use super::error::{SliceDataError, SliceDataFormat};

#[derive(Clone, Debug)]
pub(super) enum Number {
    Int(i64),
    Uint(u64),
    Float(f64),
}

#[derive(Clone, Debug)]
pub(super) enum Value {
    Bool(bool),
    Number(Number),
    String(String),
    Array(Vec<Value>),
    Object(BTreeMap<String, Value>),
}

impl Value {
    pub(super) fn object(fields: impl IntoIterator<Item = (&'static str, Value)>) -> Self {
        Self::Object(
            fields
                .into_iter()
                .map(|(key, value)| (key.to_owned(), value))
                .collect(),
        )
    }

    pub(super) fn array(values: impl IntoIterator<Item = Value>) -> Self {
        Self::Array(values.into_iter().collect())
    }

    pub(super) fn string(value: impl Into<String>) -> Self {
        Self::String(value.into())
    }

    pub(super) fn bool(value: bool) -> Self {
        Self::Bool(value)
    }

    pub(super) fn int(value: i64) -> Self {
        Self::Number(Number::Int(value))
    }

    pub(super) fn uint(value: u64) -> Self {
        Self::Number(Number::Uint(value))
    }

    pub(super) fn float(value: f64) -> Self {
        Self::Number(Number::Float(value))
    }
}

pub(super) fn dump(value: &Value, format: SliceDataFormat) -> Result<String, SliceDataError> {
    let indent = matches!(format, SliceDataFormat::Tab).then_some("\t");
    let mut out = String::new();
    write_value(value, indent, 0, &mut out)?;
    Ok(out)
}

fn write_value(
    value: &Value,
    indent: Option<&str>,
    depth: usize,
    out: &mut String,
) -> Result<(), SliceDataError> {
    match value {
        Value::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
        Value::Number(Number::Int(value)) => out.push_str(&value.to_string()),
        Value::Number(Number::Uint(value)) => out.push_str(&value.to_string()),
        Value::Number(Number::Float(value)) => out.push_str(&format_float(*value)?),
        Value::String(value) => write_string(value, out),
        Value::Array(values) => {
            if values.is_empty() {
                out.push_str("[]");
                return Ok(());
            }
            out.push_str("[\n");
            for (index, item) in values.iter().enumerate() {
                if index != 0 {
                    out.push_str(",\n");
                }
                write_indent(indent, depth + 1, out);
                write_value(item, indent, depth + 1, out)?;
            }
            out.push('\n');
            write_indent(indent, depth, out);
            out.push(']');
        }
        Value::Object(map) => {
            if map.is_empty() {
                out.push_str("{}");
                return Ok(());
            }
            out.push_str("{\n");
            for (index, (key, item)) in map.iter().enumerate() {
                if index != 0 {
                    out.push_str(",\n");
                }
                write_indent(indent, depth + 1, out);
                write_string(key, out);
                out.push_str(": ");
                write_value(item, indent, depth + 1, out)?;
            }
            out.push('\n');
            write_indent(indent, depth, out);
            out.push('}');
        }
    }
    Ok(())
}

fn write_indent(indent: Option<&str>, depth: usize, out: &mut String) {
    if let Some(indent) = indent {
        for _ in 0..depth {
            out.push_str(indent);
        }
    }
}

fn write_string(value: &str, out: &mut String) {
    out.push('"');
    for character in value.chars() {
        match character {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            character if character < ' ' => {
                out.push_str(&format!("\\u{:04x}", u32::from(character)));
            }
            character => out.push(character),
        }
    }
    out.push('"');
}

fn format_float(value: f64) -> Result<String, SliceDataError> {
    if !value.is_finite() {
        return Err(SliceDataError::NonFinite("slice data".to_owned()));
    }
    Ok(super::to_chars::format_f64(value))
}
