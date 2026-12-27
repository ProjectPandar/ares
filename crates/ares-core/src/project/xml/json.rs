use serde::de::DeserializeOwned;

use crate::SliceError;

use super::JsonRole;

pub(crate) fn deserialize_json<T: DeserializeOwned>(
    input: &[u8],
    role: JsonRole,
) -> Result<T, SliceError> {
    let value = crate::nlohmann_json::parse_stream(input).map_err(|error| {
        SliceError::InvalidInput(format!("invalid project {} JSON: {error}", role.name()))
    })?;
    let json = crate::nlohmann_json::serde_value(&value);
    serde_json::from_value(json).map_err(|error| {
        SliceError::InvalidInput(format!("invalid project {} JSON: {error}", role.name()))
    })
}
