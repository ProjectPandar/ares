use super::{SliceError, decode_option, encode_array, is_string_array, is_vector, scalar};
use crate::options::model_config_deserialize::wire;
use crate::options::registry::option_definition;
use crate::project::raw_settings::RawConfigValue;
use std::collections::BTreeMap;

pub(super) fn decode_preset_values(
    input: RawConfigValue,
    file: &str,
) -> Result<BTreeMap<String, RawConfigValue>, SliceError> {
    let RawConfigValue::Object(mut values) = input else {
        unreachable!("preset config loader receives an option object")
    };
    for (key, value) in &mut values {
        let Some(definition) = option_definition(key) else {
            continue;
        };
        let kind = definition.kind;
        let decoded = match value {
            RawConfigValue::Text(value) if is_vector(kind) || scalar::is_scalar(kind) => {
                Some(decode_option(kind, value))
            }
            RawConfigValue::List(values) if is_string_array(values) => Some(
                encode_array(kind, values)
                    .map_err(|error| wire::LexicalError::Invalid(error.to_owned()))
                    .and_then(|wire| decode_option(kind, &wire)),
            ),
            // Numeric/boolean typed representations are not preset wire strings.
            _ => None,
        };
        if let Some(decoded) = decoded {
            *value = decoded.map_err(|error| match error {
                crate::options::LexicalError::ScalarOverflow => {
                    SliceError::PresetScalarOverflow(key.clone())
                }
                crate::options::LexicalError::Invalid(message) => {
                    SliceError::InvalidInput(format!("invalid Orca option {key}: {message}"))
                }
                error => SliceError::InvalidPresetFile(crate::PresetFileFailure::PresetOption(
                    crate::PresetOptionFailure {
                        key: key.clone(),
                        file: file.to_owned(),
                        error,
                    },
                )),
            })?;
        }
    }
    Ok(values)
}
