use super::Value;
use super::number::format_number;

/// The `expr` type an option value takes: `scalar_variable_to_expr`
/// (`PlaceholderParser.cpp:1170-1232`) and `vector_element_to_expr` (`:1355-1361`).
#[derive(Clone, Copy)]
enum Scalar {
    Bool,
    Int,
    FloatOrPercent,
    /// `coPercent` and `coPercents`: legacy keeps `%`, brace uses the number.
    Percent,
    /// `coFloat` and `coFloats`: the number without its `%`.
    Float,
    /// `coString`, `coEnum` and `coStrings`: the serialized text.
    Text,
    Untyped,
}

pub(super) fn parse_value(
    raw: &str,
    kind: Option<crate::options::registry::OptionValueKind>,
    key: &str,
) -> Value {
    use crate::options::registry::OptionValueKind as Kind;
    // Registry-typed vector options keep their vector shape regardless of
    // element count — upstream vectors stay `is_vector()` even with a
    // single element, and a bare brace reference then enters
    // `vector_element_to_expr` (`PlaceholderParser.cpp:1086-1211`) instead
    // of scalar resolution.
    let (scalar, nullable) = match kind {
        Some(Kind::Int) => return parse_scalar(raw, Scalar::Int),
        Some(Kind::Float) => return parse_scalar(raw, Scalar::Float),
        Some(Kind::Percent) => return parse_scalar(raw, Scalar::Percent),
        Some(Kind::FloatOrPercent) => return parse_scalar(raw, Scalar::FloatOrPercent),
        Some(Kind::String) => return Value::String(unescape_string(raw.trim().trim_matches('"'))),
        Some(Kind::Enum) => return parse_scalar(raw, Scalar::Text),
        Some(Kind::Strings) => return parse_strings(raw),
        Some(Kind::Bool) => return untyped_list(raw, Scalar::Bool),
        Some(Kind::Point) => return parse_point_scalar(raw),
        Some(Kind::Points) => return parse_points(raw),
        Some(Kind::PointsGroups) => return parse_point_groups(raw),
        Some(Kind::Ints) => (Scalar::Int, false),
        Some(Kind::IntsNullable) => (Scalar::Int, true),
        Some(Kind::Floats) => (Scalar::Float, false),
        Some(Kind::FloatsNullable) => (Scalar::Float, true),
        Some(Kind::Percents) => (Scalar::Percent, false),
        Some(Kind::PercentsNullable) => (Scalar::Percent, true),
        Some(Kind::FloatsOrPercents) => (Scalar::FloatOrPercent, true),
        Some(Kind::Bools) => (Scalar::Bool, false),
        Some(Kind::BoolsNullable) => (Scalar::Bool, true),
        Some(Kind::Enums) => return parse_enum_vector(raw, key, false),
        Some(Kind::EnumsNullable) => return parse_enum_vector(raw, key, true),
        _ => return untyped_list(raw, Scalar::Untyped),
    };
    if raw.is_empty() {
        return Value::List(Vec::new());
    }
    Value::List(
        raw.split([';', ','])
            .map(|element| {
                if nullable && element.trim() == "nil" {
                    Value::Nil
                } else {
                    parse_scalar(element, scalar)
                }
            })
            .collect(),
    )
}

/// An option without a registry vector kind: `;` or `,` separated values become a list.
fn untyped_list(raw: &str, scalar: Scalar) -> Value {
    let mut values = raw
        .split(';')
        .map(|value| parse_scalar(value, scalar))
        .collect::<Vec<_>>();
    if values.len() == 1 {
        let value = values.remove(0);
        let comma_values = value
            .as_string()
            .split(',')
            .map(|value| parse_scalar(value, scalar))
            .collect::<Vec<_>>();
        return if comma_values.len() == 1 {
            value
        } else {
            Value::List(comma_values)
        };
    }
    Value::List(values)
}

fn parse_scalar(raw: &str, scalar: Scalar) -> Value {
    let raw = raw.trim().trim_matches('"');
    match scalar {
        Scalar::Bool if matches!(raw, "0" | "1" | "false" | "true") => {
            Value::option_bool(matches!(raw, "1" | "true"))
        }
        Scalar::Int => Value::Integer(raw.parse().unwrap()),
        Scalar::Float => raw
            .trim_end_matches('%')
            .parse()
            .map_or_else(|_| untyped(raw), Value::Number),
        Scalar::Percent => raw
            .trim_end_matches('%')
            .parse()
            .map_or_else(|_| untyped(raw), Value::Percent),
        Scalar::FloatOrPercent => {
            if let Some(percent) = raw.strip_suffix('%')
                && let Ok(value) = percent.parse()
            {
                return Value::Percent(value);
            }
            raw.parse().map_or_else(|_| untyped(raw), Value::Number)
        }
        Scalar::Text => Value::String(unescape_string(raw)),
        Scalar::Bool | Scalar::Untyped => untyped(raw),
    }
}

fn untyped(raw: &str) -> Value {
    if let Ok(value) = raw.parse::<f64>() {
        Value::Number(value)
    } else if raw == "true" || raw == "false" {
        Value::Bool(raw == "true")
    } else {
        Value::String(raw.to_owned())
    }
}

fn parse_enum_vector(raw: &str, key: &str, nullable: bool) -> Value {
    if raw.is_empty() {
        return Value::List(Vec::new());
    }
    let values = enum_values(key);
    Value::List(
        raw.split([';', ','])
            .map(|element| {
                let element = element.trim().trim_matches('"');
                if nullable && element == "nil" {
                    return Value::Nil;
                }
                if let Some(index) =
                    values.and_then(|values| values.iter().position(|value| *value == element))
                {
                    return Value::Enum {
                        index: index as i64,
                        text: element.to_owned(),
                    };
                }
                if let Some((index, text)) = values.and_then(|values| {
                    let index = element.parse::<usize>().ok()?;
                    values.get(index).map(|text| (index, (*text).to_owned()))
                }) {
                    return Value::Enum {
                        index: index as i64,
                        text,
                    };
                }
                Value::String(element.to_owned())
            })
            .collect(),
    )
}

fn enum_values(key: &str) -> Option<&'static [&'static str]> {
    use crate::options::registry::{option_definition, option_metadata};
    let definition = option_definition(key)?;
    definition
        .enum_type_keys
        .or_else(|| option_metadata(key).map(|metadata| metadata.enum_values))
}

fn parse_point_scalar(raw: &str) -> Value {
    let raw = raw.trim().trim_matches('"');
    match parse_point(raw) {
        Some((x, y)) => Value::String(format!("{},{}", format_number(x), format_number(y))),
        None => Value::String(raw.to_owned()),
    }
}

fn parse_points(raw: &str) -> Value {
    let raw = raw.trim().trim_matches('"');
    if raw.is_empty() {
        return Value::List(Vec::new());
    }
    Value::List(
        raw.split(',')
            .filter_map(|element| parse_point(element.trim().trim_matches('"')))
            .map(|(x, y)| Value::Point { x, y })
            .collect(),
    )
}

fn parse_point_groups(raw: &str) -> Value {
    let raw = raw.trim();
    if raw.is_empty() {
        return Value::List(Vec::new());
    }
    Value::List(
        raw.split('#')
            .map(|group| Value::PointsGroup(group.trim().trim_matches('"').to_owned()))
            .collect(),
    )
}

fn parse_point(raw: &str) -> Option<(f64, f64)> {
    let raw = raw.trim().trim_matches('"');
    let separator = if raw.contains(',') { ',' } else { 'x' };
    let mut parts = raw.split(separator);
    let x = parts.next()?.trim().parse().ok()?;
    let y = parts.next()?.trim().parse().ok()?;
    parts.next().is_none().then_some((x, y))
}

fn parse_strings(raw: &str) -> Value {
    if raw.is_empty() {
        return Value::List(Vec::new());
    }
    let mut values = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut escaped = false;
    for character in raw.chars() {
        if escaped {
            current.push(character);
            escaped = false;
            continue;
        }
        match character {
            '\\' => {
                current.push(character);
                escaped = true;
            }
            '"' => {
                current.push(character);
                quoted = !quoted;
            }
            ';' if !quoted => {
                values.push(Value::String(unescape_token(&current)));
                current.clear();
            }
            _ => current.push(character),
        }
    }
    values.push(Value::String(unescape_token(&current)));
    Value::List(values)
}

fn unescape_token(raw: &str) -> String {
    let raw = raw.trim();
    let raw = raw
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
        .unwrap_or(raw);
    unescape_string(raw)
}

fn unescape_string(raw: &str) -> String {
    let mut output = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(character) = chars.next() {
        if character != '\\' {
            output.push(character);
            continue;
        }
        match chars.next() {
            Some('n') => output.push('\n'),
            Some('r') => output.push('\r'),
            Some('t') => output.push('\t'),
            Some('\\') => output.push('\\'),
            Some('"') => output.push('"'),
            Some(other) => {
                output.push('\\');
                output.push(other);
            }
            None => output.push('\\'),
        }
    }
    output
}
