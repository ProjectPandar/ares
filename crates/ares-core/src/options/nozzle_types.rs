//! CLI nozzle-volume and extruder type sizing (`OrcaSlicer.cpp:482-510,3415-3495`).

use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};
use crate::{NozzleVolumeType, NozzleVolumeTypes, SliceError};

use super::{json_deserialize, overrides::ConfigOverrides};
use crate::OptionValueKind;

pub(crate) fn per_nozzle<T: Copy>(configured: &[T], default: T, nozzle_count: usize) -> Vec<T> {
    let mut result = vec![default; nozzle_count];
    if let Some(first) = configured.first() {
        for (index, slot) in result.iter_mut().enumerate() {
            *slot = configured.get(index).copied().unwrap_or(*first);
        }
    }
    result
}

pub(crate) fn volume_name(value: NozzleVolumeType) -> &'static str {
    match value {
        NozzleVolumeType::Standard => "Standard",
        NozzleVolumeType::HighFlow => "High Flow",
        NozzleVolumeType::Hybrid => "Hybrid",
        NozzleVolumeType::TpuHighFlow => "TPU High Flow",
        NozzleVolumeType::E3dHighFlow => "E3D High Flow",
        NozzleVolumeType::ExtraHighFlow => "Extra High Flow",
    }
}

fn decode_volume_strings(
    raw: &ProjectSettingsRaw,
    key: &str,
) -> Result<Option<Vec<String>>, SliceError> {
    let Some(value) = raw.get(key) else {
        return Ok(None);
    };
    let value = match value {
        RawConfigValue::Text(token) => json_deserialize::decode(OptionValueKind::Enums, token)
            .map_err(SliceError::InvalidInput)?,
        value => value.clone(),
    };
    let mut values = Vec::with_capacity(value.len());
    for index in 0..value.len() {
        let token = value
            .element(index)
            .and_then(RawConfigValue::token)
            .ok_or_else(|| SliceError::InvalidInput(format!("{key} has no enum token")))?;
        values.push(token);
    }
    Ok(Some(values))
}

fn parse_volume_names(names: Vec<String>) -> Result<Vec<NozzleVolumeType>, SliceError> {
    let array = names
        .into_iter()
        .map(serde_json::Value::String)
        .collect::<Vec<_>>();
    serde_json::from_value::<NozzleVolumeTypes>(serde_json::Value::Array(array))
        .map(|types| types.0)
        .map_err(|error| SliceError::InvalidInput(format!("invalid nozzle_volume_type: {error}")))
}

pub(crate) fn raw_volume_types(
    raw: &ProjectSettingsRaw,
    key: &str,
) -> Result<Vec<NozzleVolumeType>, SliceError> {
    match decode_volume_strings(raw, key)? {
        Some(names) if !names.is_empty() => parse_volume_names(names),
        _ => Ok(Vec::new()),
    }
}

/// Current (pre-CLI-override) types sized by the 2.5.5 per-nozzle rule.
pub(crate) fn current_volume_types(
    raw: &ProjectSettingsRaw,
    nozzle_count: usize,
) -> Result<Vec<NozzleVolumeType>, SliceError> {
    let mut configured = raw_volume_types(raw, "nozzle_volume_type")?;
    if configured.is_empty() {
        configured = raw_volume_types(raw, "default_nozzle_volume_type")?;
    }
    Ok(per_nozzle(
        &configured,
        NozzleVolumeType::Standard,
        nozzle_count,
    ))
}

/// Normalizes the CLI effective volume types to one entry per nozzle, writes the sized
/// list into the project raw document and returns it.
pub(crate) fn normalize_cli_volume_types(
    raw: &mut ProjectSettingsRaw,
    overrides: &ConfigOverrides,
    nozzle_count: usize,
    loaded_default: &[NozzleVolumeType],
) -> Result<Vec<NozzleVolumeType>, SliceError> {
    let cli = overrides.tokens("nozzle_volume_type");
    let mut configured = match cli {
        Some(tokens) if !tokens.is_empty() => parse_volume_names(tokens.to_vec())?,
        _ => raw_volume_types(raw, "nozzle_volume_type")?,
    };
    if configured.is_empty() {
        // OrcaSlicer.cpp:485-499: only the loaded printer's default applies;
        // command-line default_nozzle_volume_type is in m_extra_config and
        // does not override m_print_config here.
        configured = loaded_default.to_vec();
    }
    let types = per_nozzle(&configured, NozzleVolumeType::Standard, nozzle_count);
    let names = types
        .iter()
        .map(|value| volume_name(*value).to_owned())
        .collect::<Vec<_>>();
    raw.insert_strings("nozzle_volume_type", &names);
    Ok(types)
}
