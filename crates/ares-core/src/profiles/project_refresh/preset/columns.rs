use crate::{
    SliceError,
    options::overrides::dirty_columns,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

/// `OrcaSlicer.cpp:3348-3365`: a refreshed process takes its printer list from
/// the system preset; the last key moves into the dropped entry's place.
pub(super) fn drop_compatible_printers(dirty: &mut [String]) -> Result<bool, SliceError> {
    let Some(column) = dirty.first_mut() else {
        return Ok(false);
    };
    let (mut keys, _) =
        crate::options::model_config_deserialize::wire::decode_string_vector_prefix(column);
    let Some(index) = keys.iter().position(|key| key == "compatible_printers") else {
        return Ok(false);
    };
    keys.swap_remove(index);
    *column = dirty_columns::encode(keys)?;
    Ok(true)
}

pub(in crate::profiles) fn strings(raw: &ProjectSettingsRaw, key: &str) -> Vec<String> {
    let Some(value) = raw.get(key) else {
        return Vec::new();
    };
    match value {
        RawConfigValue::List(values) => values
            .iter()
            .map(|value| match value {
                RawConfigValue::Text(text) => text.clone(),
                other => other.token().unwrap_or_default(),
            })
            .collect(),
        RawConfigValue::Text(text) => vec![text.clone()],
        _ => Vec::new(),
    }
}
