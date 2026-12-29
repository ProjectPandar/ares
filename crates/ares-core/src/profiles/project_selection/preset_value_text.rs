//! `ConfigValueFormatter.cpp::get_string_value` for the unsaved-preset dialog rows.

use crate::{OptionValueKind as K, project::raw_settings::RawConfigValue};

pub(super) fn get_string_value(key: &str, value: Option<&RawConfigValue>) -> String {
    let Some(value) = value else {
        return "N/A".to_owned();
    };
    let mut parts = key.splitn(2, '#');
    let base = parts.next().unwrap_or(key);
    let index = parts.next().and_then(|index| index.parse::<usize>().ok());
    let kind = crate::option_definition(base).map(|definition| definition.kind);
    if let Some(index) = index {
        let RawConfigValue::List(values) = value else {
            return "N/A".to_owned();
        };
        return values
            .get(index)
            .map(|item| scalar(base, item, kind))
            .unwrap_or_else(|| "Undefined".to_owned());
    }
    match value {
        RawConfigValue::List(values) => {
            if values.is_empty()
                && matches!(
                    base,
                    "compatible_printers" | "compatible_prints" | "default_filament_profile"
                )
            {
                return "All".to_owned();
            }
            if values.iter().any(|value| {
                matches!(value, RawConfigValue::Null)
                    || matches!(value, RawConfigValue::Text(text) if text == "nil")
            }) {
                return "N/A".to_owned();
            }
            values
                .iter()
                .map(|value| scalar(base, value, kind))
                .collect::<Vec<_>>()
                .join("\n")
        }
        value => scalar(base, value, kind),
    }
}

fn scalar(key: &str, value: &RawConfigValue, kind: Option<K>) -> String {
    if matches!(value, RawConfigValue::Null) {
        return "N/A".to_owned();
    }
    let Some(token) = value.token() else {
        return "N/A".to_owned();
    };
    match kind {
        Some(K::Bool | K::Bools | K::BoolsNullable) => {
            if matches!(token.as_str(), "1" | "true" | "True") {
                "true".to_owned()
            } else {
                "false".to_owned()
            }
        }
        Some(K::Percent | K::Percents | K::PercentsNullable) => {
            if token.ends_with('%') {
                token
            } else {
                format!("{token}%")
            }
        }
        _ => {
            let _ = key;
            token
        }
    }
}
