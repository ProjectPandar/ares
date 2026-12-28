//! Variable-length `filament_dev_*` project option joining, splitting and value counts
//! (`PresetBundle.cpp:108-206, 6500-6720`, `PrintConfig.cpp:11446-11496`, v2.5.5).

use std::collections::BTreeMap;

use super::keys;
use crate::{
    SliceError,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

pub(crate) const COUNT_KEY: &str = "filament_dev_value_count";

pub(crate) const DEV_KEYS: &[&str] = &[
    "filament_dev_ams_drying_ams_limitations",
    "filament_dev_ams_drying_temperature",
    "filament_dev_ams_drying_time",
    "filament_dev_ams_drying_heat_distortion_temperature",
    "filament_dev_chamber_drying_bed_temperature",
    "filament_dev_chamber_drying_time",
    "filament_dev_drying_softening_temperature",
    "filament_dev_drying_cooling_temperature",
];

pub(crate) fn dev_key(key: &str) -> bool {
    DEV_KEYS.contains(&key)
}

fn decode_list(key: &str, value: &RawConfigValue) -> Result<Vec<RawConfigValue>, SliceError> {
    match value {
        RawConfigValue::List(values) => Ok(values.clone()),
        RawConfigValue::Text(wire) => {
            let definition = crate::option_definition(key)
                .ok_or_else(|| SliceError::InvalidInput(format!("unknown Orca option {key}")))?;
            let decoded = crate::options::json_deserialize::decode(definition.kind, wire).map_err(
                |error| SliceError::InvalidInput(format!("invalid Orca option {key}: {error}")),
            )?;
            match decoded {
                RawConfigValue::List(values) => Ok(values),
                _ => Err(SliceError::InvalidInput(format!(
                    "invalid Orca option {key}: expected a vector"
                ))),
            }
        }
        _ => Err(SliceError::InvalidInput(format!(
            "invalid Orca option {key}: expected a vector"
        ))),
    }
}

fn default_list(key: &str) -> Result<Vec<RawConfigValue>, SliceError> {
    let value = keys::default_value(key)?
        .ok_or_else(|| SliceError::InvalidInput(format!("Orca option {key} has no default")))?;
    let values = decode_list(key, &value)?;
    if !values.is_empty() {
        return Ok(values);
    }
    // `PrintConfigDef` defaults are never empty for these vectors; keep the decoder contract strict.
    Ok(values)
}

fn value_list(key: &str, value: &RawConfigValue) -> Result<Vec<RawConfigValue>, SliceError> {
    let list = decode_list(key, value)?;
    if list.is_empty() {
        default_list(key)
    } else {
        Ok(list)
    }
}

fn count_list(result: &ProjectSettingsRaw) -> Vec<String> {
    result
        .get(COUNT_KEY)
        .map(|value| match value {
            RawConfigValue::List(values) => values
                .iter()
                .filter_map(RawConfigValue::token)
                .collect::<Vec<_>>(),
            other => other.token().map(|v| vec![v]).unwrap_or_default(),
        })
        .unwrap_or_default()
}

/// `PrintConfig.cpp:11465-11489` (v2.5.5): rebuild every variable-length filament option
/// from the slot configs, recording each slot's value count. `preserved` keys stay untouched.
pub(crate) fn set_filament_dev_options<'a>(
    result: &mut ProjectSettingsRaw,
    filaments: impl Iterator<Item = Option<&'a ProjectSettingsRaw>>,
    preserved: Option<&ProjectSettingsRaw>,
) -> Result<(), SliceError> {
    let configs: Vec<Option<&ProjectSettingsRaw>> = filaments.collect();
    let mut counts = count_list(result);
    for key in DEV_KEYS {
        if preserved.is_some_and(|project| project.contains_key(key))
            || !configs
                .iter()
                .flatten()
                .any(|config| config.contains_key(key))
        {
            continue;
        }
        let prefix = format!("{key}:");
        counts.retain(|entry| !entry.starts_with(&prefix));
        let mut values = Vec::new();
        let mut entry = prefix;
        for config in &configs {
            let default;
            let source = if let Some(value) = config.and_then(|raw| raw.get(key)) {
                value
            } else {
                default = keys::default_value(key)?.ok_or_else(|| {
                    SliceError::InvalidInput(format!("missing default for {key}"))
                })?;
                &default
            };
            let list = value_list(key, source)?;
            if entry.ends_with(':') {
                entry.push_str(&list.len().to_string());
            } else {
                entry.push(',');
                entry.push_str(&list.len().to_string());
            }
            values.extend(list);
        }
        result.insert((*key).to_owned(), RawConfigValue::List(values));
        if configs.len() > 1 {
            let total: usize = result.get(key).map_or(0, |value| value.len());
            if total > configs.len() {
                counts.push(entry);
            }
        }
    }
    if counts.is_empty() {
        result.remove(COUNT_KEY);
    } else {
        result.insert(
            COUNT_KEY.to_owned(),
            RawConfigValue::List(counts.into_iter().map(RawConfigValue::Text).collect()),
        );
    }
    Ok(())
}

fn parse_counts(text: &str) -> Vec<usize> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut counts = Vec::new();
    for part in text.split(',') {
        if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return Vec::new();
        }
        let Ok(value) = part.parse::<usize>() else {
            return Vec::new();
        };
        if value == 0 {
            return Vec::new();
        }
        counts.push(value);
    }
    counts
}

fn counts_match(counts: &[usize], total: usize) -> bool {
    let mut remaining = total;
    for &count in counts {
        if count > remaining {
            return false;
        }
        remaining -= count;
    }
    remaining == 0
}

fn guess_counts(
    key: &str,
    total: usize,
    slot_presets: &[Option<&ProjectSettingsRaw>],
) -> Result<Vec<usize>, SliceError> {
    let mut counts = vec![0usize; slot_presets.len()];
    let mut known = 0usize;
    let mut unknown = 0usize;
    for (index, preset) in slot_presets.iter().enumerate() {
        let length = match preset.and_then(|raw| raw.get(key)) {
            Some(value) => decode_list(key, value)?.len(),
            None => 0,
        };
        if length > 0 {
            counts[index] = length;
            known += length;
        } else {
            unknown += 1;
        }
    }
    if known > total {
        return Ok(Vec::new());
    }
    let rest = total - known;
    if unknown == 0 {
        return Ok((rest == 0).then_some(counts).unwrap_or_default());
    }
    if rest == 0 || !rest.is_multiple_of(unknown) {
        return Ok(Vec::new());
    }
    for count in &mut counts {
        if *count == 0 {
            *count = rest / unknown;
        }
    }
    Ok(counts)
}

/// `PresetBundle.cpp:157-198` (`FilamentDevValueSplitter`, v2.5.5): splits joined project
/// vectors back to each filament slot using saved counts, installed lengths, then an even split.
pub(crate) struct FilamentDevValueSplitter {
    offsets: BTreeMap<String, Vec<usize>>,
}

impl FilamentDevValueSplitter {
    pub(crate) fn new(
        config: &mut ProjectSettingsRaw,
        slot_presets: &[Option<&ProjectSettingsRaw>],
    ) -> Result<Self, SliceError> {
        let mut saved = BTreeMap::new();
        if let Some(value) = config.get(COUNT_KEY) {
            let values = match value {
                RawConfigValue::List(values) => values.clone(),
                other => vec![other.clone()],
            };
            for entry in values {
                let Some(text) = entry.token() else { continue };
                let Some((key, counts)) = text.split_once(':') else {
                    continue;
                };
                saved.insert(key.to_owned(), parse_counts(counts));
            }
        }
        config.remove(COUNT_KEY);
        let mut offsets = BTreeMap::new();
        let num_filaments = slot_presets.len();
        if num_filaments == 0 {
            return Ok(Self { offsets });
        }
        let no_presets = vec![None; num_filaments];
        for key in DEV_KEYS {
            let Some(joined) = config.get(key) else {
                continue;
            };
            let total = decode_list(key, joined)?.len();
            let counts = match saved.get(*key) {
                Some(counts) if counts.len() == num_filaments && counts_match(counts, total) => {
                    counts.clone()
                }
                _ => {
                    let guessed = guess_counts(key, total, slot_presets)?;
                    if !guessed.is_empty() {
                        guessed
                    } else {
                        guess_counts(key, total, &no_presets)?
                    }
                }
            };
            if counts.is_empty() {
                continue;
            }
            let mut starts = Vec::with_capacity(num_filaments + 1);
            starts.push(0);
            for count in counts {
                starts.push(starts.last().copied().unwrap_or(0) + count);
            }
            offsets.insert((*key).to_owned(), starts);
        }
        Ok(Self { offsets })
    }

    pub(crate) fn split(
        &self,
        config: &ProjectSettingsRaw,
        key: &str,
        filament: usize,
    ) -> Result<Option<Vec<RawConfigValue>>, SliceError> {
        let Some(offsets) = self.offsets.get(key) else {
            return Ok(None);
        };
        if filament + 1 >= offsets.len() {
            return Ok(None);
        }
        let Some(value) = config.get(key) else {
            return Ok(None);
        };
        let values = decode_list(key, value)?;
        let start = offsets[filament];
        let end = offsets[filament + 1];
        Ok(Some(values[start..end].to_vec()))
    }

    /// `configs[i].option(key, false)->set_at(other_opt, 0, i)`: a resolved slot gets its slice,
    /// an unresolved one the value at `filament` or the first value, as a one-element vector.
    pub(crate) fn slot_value(
        &self,
        config: &ProjectSettingsRaw,
        key: &str,
        filament: usize,
    ) -> Result<Option<Vec<RawConfigValue>>, SliceError> {
        if let Some(part) = self.split(config, key, filament)? {
            return Ok(Some(part));
        }
        let Some(value) = config.get(key) else {
            return Ok(None);
        };
        let values = decode_list(key, value)?;
        Ok(values
            .get(filament)
            .or_else(|| values.first())
            .cloned()
            .map(|value| vec![value]))
    }
}

/// Replace every device option in `slot` with the slot's split values (or its fallback value).
pub(crate) fn split_project_slot(
    project: &mut ProjectSettingsRaw,
    splitter: &FilamentDevValueSplitter,
    source: &ProjectSettingsRaw,
    slot: usize,
) -> Result<(), SliceError> {
    for key in DEV_KEYS {
        if let Some(values) = splitter.slot_value(source, key, slot)? {
            project.insert((*key).to_owned(), RawConfigValue::List(values));
        }
    }
    Ok(())
}

/// `store_filament_dev_value_counts` (`PresetBundle.cpp:128-147`, v2.5.5): write one entry
/// per complete device option: `key:count1,count2,...`.
pub(crate) fn store_counts(
    out: &mut ProjectSettingsRaw,
    presets: &[&ProjectSettingsRaw],
) -> Result<(), SliceError> {
    let mut entries = Vec::new();
    for key in DEV_KEYS {
        let mut entry = format!("{key}:");
        let mut complete = true;
        for (index, preset) in presets.iter().enumerate() {
            let value = preset.get(key).map(|value| decode_list(key, value));
            let Some(Ok(list)) = value else {
                complete = false;
                break;
            };
            let list = if list.is_empty() {
                default_list(key)?
            } else {
                list
            };
            if index > 0 {
                entry.push(',');
            }
            entry.push_str(&list.len().to_string());
        }
        if complete && !presets.is_empty() {
            entries.push(entry);
        }
    }
    if entries.is_empty() {
        out.remove(COUNT_KEY);
    } else {
        out.insert(
            COUNT_KEY.to_owned(),
            RawConfigValue::List(entries.into_iter().map(RawConfigValue::Text).collect()),
        );
    }
    Ok(())
}

/// A device option list for joining: an empty stored vector contributes its default (`fill_empty_filament_dev_options`).
pub(crate) fn filled_list(
    key: &str,
    value: Option<&RawConfigValue>,
) -> Result<Vec<RawConfigValue>, SliceError> {
    match value {
        Some(value) => value_list(key, value),
        None => default_list(key),
    }
}
