use regex::Regex;
use serde_json::Value;

use super::OptionCase;

#[cfg(test)]
#[path = "range_bound_tests.rs"]
mod range_bound_tests;

pub(super) fn strip_comments(source: &str) -> String {
    Regex::new(r"(?s)/\*.*?\*/|//[^\n]*")
        .unwrap()
        .replace_all(source, "")
        .into_owned()
}

pub(super) fn raw_numeric_bounds(block: &str) -> Option<(f64, f64)> {
    numeric_bounds(block)
}

pub(super) fn lower_bound(block: &str) -> Option<f64> {
    numeric_bound(block, "min")?.ok()
}

pub(super) fn upper_bound(block: &str) -> Option<f64> {
    numeric_bound(block, "max")?.ok()
}

// None means no assignment; Err means an expression we cannot interpret.
pub(super) fn numeric_bound(block: &str, name: &str) -> Option<Result<f64, ()>> {
    let active = strip_comments(block);
    let assignment = Regex::new(&format!(r"def->{name}\s*=\s*([^;]+);")).unwrap();
    let captures = assignment.captures(&active)?;
    let token = captures[1].trim();
    Some(match token {
        "max_temp" => Ok(1500.0),
        "-max_temp" => Ok(-1500.0),
        _ => token
            .strip_suffix(['f', 'F'])
            .filter(|literal| literal.contains(['.', 'e', 'E']))
            .unwrap_or(token)
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite())
            .ok_or(()),
    })
}

pub(super) fn numeric_bounds(block: &str) -> Option<(f64, f64)> {
    Some((lower_bound(block)?, upper_bound(block)?))
}

pub(super) fn incomplete_numeric_domain(block: &str) -> &'static str {
    match (numeric_bound(block, "min"), numeric_bound(block, "max")) {
        (Some(Err(())), _) | (_, Some(Err(()))) => {
            "unsupported numeric bound expression; endpoints and full-range seed unverified"
        }
        (None, Some(Ok(_))) => "source minimum is unbounded; no declared lower endpoint",
        (Some(Ok(_)), None) => "source maximum is unbounded; no declared upper endpoint",
        (None, None) => "source minimum and maximum are unbounded; no declared endpoints",
        (Some(Ok(_)), Some(Ok(_))) => "non-increasing numeric bounds; legal range unverified",
    }
}

pub(super) fn seeded_interior(key: &str, minimum: f64, maximum: f64, integer: bool) -> f64 {
    let hash = key.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
    });
    let ratio = 0.2 + (hash % 600_001) as f64 / 1_000_000.0;
    let value = minimum + ratio * (maximum - minimum);
    if integer {
        value.round().clamp(minimum + 1.0, maximum - 1.0)
    } else {
        // Quantize to the milligrid upstream `opt_serialize` writes (3
        // decimals): raw `ratio`-scaled floats carry binary noise
        // (`590.6709999999999`) that serializes differently (`590.671`),
        // making the application check report a false mismatch.
        (value * 1000.0).round() / 1000.0
    }
}

pub(super) fn numeric_case(value: f64, entry: &Value, option_type: &str) -> OptionCase {
    let rendered = if option_type.contains("Int") {
        format!("{value:.0}")
    } else if option_type.contains("Percent") {
        format!("{}%", serialize_percent_probe(value))
    } else {
        value.to_string()
    };
    case(&rendered, entry)
}

// Config.hpp:1179-1185 (ConfigOptionPercent) and 1294-1300
// (ConfigOptionFloatOrPercent): default ostringstream precision is six.
fn serialize_percent_probe(value: f64) -> String {
    let scientific = format!("{value:.5e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap();
    let exponent: i32 = exponent.parse().unwrap();
    if !(-4..6).contains(&exponent) {
        let mantissa = mantissa.trim_end_matches('0').trim_end_matches('.');
        format!("{mantissa}e{exponent:+03}")
    } else {
        let precision = usize::try_from(5 - exponent).unwrap();
        let rounded: f64 = scientific.parse().unwrap();
        let rendered = format!("{rounded:.precision$}");
        if precision == 0 {
            rendered
        } else {
            rendered
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_owned()
        }
    }
}

pub(super) fn case(value: &str, entry: &Value) -> OptionCase {
    let scalar = Value::String(value.to_owned());
    let value = if entry.get("key").and_then(Value::as_str) == Some("extruder_printable_area") {
        // Config.hpp:1638-1647::vserialize emits one string per polygon group.
        Value::Array(
            value
                .split('#')
                .map(|group| Value::String(group.into()))
                .collect(),
        )
    } else if entry.get("key").and_then(Value::as_str) == Some("wrapping_exclude_area") {
        // ConfigOptionPoints::vserialize: one string per point; no points is [].
        Value::Array(if value.is_empty() {
            Vec::new()
        } else {
            value
                .split(',')
                .map(|point| Value::String(point.into()))
                .collect()
        })
    } else if entry.get("wire_shape").and_then(Value::as_str) == Some("array") {
        Value::Array(vec![scalar])
    } else {
        scalar
    };
    OptionCase { value: Some(value) }
}
