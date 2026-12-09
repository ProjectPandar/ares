use std::borrow::Cow;

use super::super::model_config_deserialize::wire::saturate_vector_element;
use crate::project::raw_settings::RawConfigValue;

pub(super) fn saturate_nullable_percent_raw(value: &mut RawConfigValue) {
    match value {
        RawConfigValue::Text(text) => {
            let elements: Vec<_> = text
                .split(',')
                .map(|item| saturate_vector_element(item).map_or(Cow::Borrowed(item), Cow::Owned))
                .collect();
            if elements.iter().any(|item| matches!(item, Cow::Owned(_))) {
                *text = elements.join(",");
            }
        }
        RawConfigValue::List(items) => {
            for item in items {
                if let RawConfigValue::Text(text) = item
                    && let Some(bound) = saturate_vector_element(text)
                {
                    *text = bound;
                }
            }
        }
        _ => {}
    }
}
