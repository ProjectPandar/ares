use std::collections::BTreeMap;

use super::invalid;
use crate::{OptionValueKind, SliceError, project::raw_settings::RawConfigValue};

/// A loaded filament file's empty `filament_options_with_variant` list counts as
/// the registered PrintConfigDef default once per variant of that file
/// (`OrcaSlicer.cpp:3753-3759`, `Config.hpp:563-566`; ARD-0131).
pub(super) fn normalize_loaded_filament_variants(
    fields: &mut BTreeMap<String, RawConfigValue>,
) -> Result<(), SliceError> {
    crate::options::json_deserialize::normalize_empty_vector_strings(fields);
    crate::options::json_deserialize::normalize_scalar_arrays(fields).map_err(invalid)?;
    let variant_count = if fields.contains_key("filament_extruder_variant") {
        raw_vector_len(fields, "filament_extruder_variant")
    } else {
        1
    };
    if variant_count == 0 {
        return Ok(());
    }
    for &key in crate::filament_options_with_variant() {
        if key == "filament_extruder_variant" {
            continue;
        }
        let Some(definition) = crate::option_definition(key) else {
            continue;
        };
        let empty = fields.get(key).is_some_and(|value| match value {
            RawConfigValue::List(values) => {
                values.is_empty()
                    || (definition.kind != OptionValueKind::Strings
                        && matches!(values.first(), Some(RawConfigValue::Text(text)) if text.is_empty()))
            }
            _ => false,
        });
        if !empty {
            continue;
        }
        let Some(RawConfigValue::List(defaults)) =
            crate::profiles::filament_definition_default_value(key)?
        else {
            continue;
        };
        let Some(default) = defaults.into_iter().next() else {
            continue;
        };
        fields.insert(
            key.to_owned(),
            RawConfigValue::List(vec![default; variant_count]),
        );
    }
    Ok(())
}

fn raw_vector_len(fields: &BTreeMap<String, RawConfigValue>, key: &str) -> usize {
    match fields.get(key) {
        Some(RawConfigValue::List(values)) => values.len(),
        Some(RawConfigValue::Text(token)) => crate::option_definition(key)
            .and_then(|definition| {
                crate::options::json_deserialize::decode(definition.kind, token).ok()
            })
            .map_or(1, |decoded| decoded.len()),
        Some(value) => value.len(),
        None => 0,
    }
}
