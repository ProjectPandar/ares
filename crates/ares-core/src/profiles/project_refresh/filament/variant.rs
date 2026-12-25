use crate::{SliceError, project::raw_settings::RawConfigValue};

pub(super) fn variant_counts(
    raw: &crate::project::raw_settings::ProjectSettingsRaw,
    count: usize,
    trailing: usize,
) -> Vec<usize> {
    let mut counts = vec![1usize; count];
    let Some(RawConfigValue::List(ids)) = raw.get("filament_self_index") else {
        return counts;
    };
    let ids: Vec<i32> = ids
        .iter()
        .take(ids.len().saturating_sub(trailing))
        .filter_map(|value| value.token()?.parse::<i32>().ok())
        .collect();
    if ids.len() < count || ids.iter().copied().max() != Some(count as i32) {
        return counts;
    }
    let (mut current, mut group) = (0i32, 0usize);
    for id in ids {
        if id > current {
            current = id;
            counts[group] = 1;
            group += 1;
        } else if group > 0 {
            counts[group - 1] += 1;
        }
    }
    counts
}

pub(super) fn replace_variants(
    mut old: Vec<RawConfigValue>,
    mut source: Vec<RawConfigValue>,
    (restore, pad): (&[Option<usize>], bool),
    (start, old_count, new_count): (usize, usize, usize),
    key: &str,
) -> Result<Vec<RawConfigValue>, SliceError> {
    if source.len() != new_count {
        if !pad {
            return Err(SliceError::InvalidInput(format!(
                "filament preset {key} has {} values for {new_count} variants",
                source.len()
            )));
        }
        let pad_value = source
            .first()
            .cloned()
            .or_else(|| {
                crate::options::registry::option_definition(key)
                    .map(|definition| RawConfigValue::Text(definition.default_value.to_owned()))
            })
            .ok_or_else(|| {
                SliceError::InvalidInput(format!("filament preset {key} must not be empty"))
            })?;
        source.resize(new_count, pad_value);
    }
    if old.len() < start + old_count {
        // `ConfigOptionVector::resize` (`Config.hpp:698-715`) extends with its own front value.
        let pad = old
            .first()
            .cloned()
            .or_else(|| source.first().cloned())
            .ok_or_else(|| {
                SliceError::InvalidInput(format!("filament preset {key} must not be empty"))
            })?;
        old.resize(start + old_count, pad);
    }
    let inserted = source
        .into_iter()
        .enumerate()
        .map(|(index, value)| {
            restore
                .get(index)
                .copied()
                .flatten()
                .and_then(|restore| old.get(restore))
                .cloned()
                .unwrap_or(value)
        })
        .collect::<Vec<_>>();
    old.splice(start..start + old_count, inserted);
    Ok(old)
}

pub(super) fn vector(value: &RawConfigValue) -> Vec<RawConfigValue> {
    match value {
        RawConfigValue::List(values) => values.clone(),
        _ => unreachable!("preset vectors have been normalized before application"),
    }
}
