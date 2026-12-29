//! The indexed filament merge for a fresh STL loaded by the CLI.

use std::ops::Range;

use crate::{
    OrcaInt, SliceError, filament_options_with_variant, option_definition,
    options::json_deserialize::{decode, deserialize_config_values},
    profiles::composition::ComposedProfile,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

const VARIANT: &str = "filament_extruder_variant";
const STANDARD: &str = "Direct Drive Standard";
pub(super) const SELF_INDEX: &str = "filament_self_index";

pub(super) fn merge_dense_variants(
    composed: &mut ComposedProfile,
    raw: &mut ProjectSettingsRaw,
    filaments: &[ProjectSettingsRaw],
) -> Result<(), SliceError> {
    let count = filaments.len();
    for (slot, source) in filaments.iter().enumerate() {
        for (key, _) in source.entries() {
            if is_skipped_non_variant(key) {
                continue;
            }
            merge_non_variant_slot(raw, source, key, slot)?;
        }
    }
    let ownership = vector(raw, SELF_INDEX)?;
    let mut self_index: Vec<OrcaInt> = if old_variant_widths(&ownership, filaments.len()).is_some()
    {
        ownership
            .iter()
            .map(|owner| {
                owner
                    .token()
                    .and_then(|token| token.parse::<i32>().ok())
                    .map_or(OrcaInt(1), OrcaInt)
            })
            .collect()
    } else {
        (1..=filaments.len())
            .map(|slot| OrcaInt(slot as i32))
            .collect()
    };
    let (mut merged, widths) = prepare_old_variants(raw, filaments, ownership)?;
    let mut new_counts = Vec::with_capacity(filaments.len());
    let mut start = 0usize;
    for (source, width) in filaments.iter().zip(widths) {
        let old = start..start + width;
        let source_variants = if source.contains_key(VARIANT) {
            vector(source, VARIANT)?
        } else {
            vec![RawConfigValue::Text(STANDARD.to_owned())]
        };
        let new_count = source_variants.len();
        let kept = kept_variant_indices(&mut merged, &source_variants, old.clone(), count)?;
        let padded: Vec<usize> = kept
            .iter()
            .map(|index| index.unwrap_or(old.start))
            .collect();
        for &key in filament_options_with_variant() {
            splice_dense_variants(&mut merged, source, key, (old.clone(), &kept, &padded))?;
        }
        new_counts.push(new_count);
        start += new_count;
    }
    if let Some(variants) = merged.get(VARIANT) {
        self_index.resize(variants.len(), OrcaInt(1));
        let owners = new_counts
            .into_iter()
            .enumerate()
            .flat_map(|(slot, count)| std::iter::repeat_n(OrcaInt((slot + 1) as i32), count));
        for (entry, owner) in self_index.iter_mut().zip(owners) {
            *entry = owner;
        }
    }
    merged.insert(
        SELF_INDEX.to_owned(),
        RawConfigValue::List(
            self_index
                .iter()
                .map(|index| RawConfigValue::Text(index.0.to_string()))
                .collect(),
        ),
    );
    merged.normalize_filament_values_to_variants();
    merged.remove(SELF_INDEX);
    raw.extend_raw(&merged);
    crate::profiles::set_filament_dev_options(raw, filaments.iter().map(Some), None)?;
    raw.insert(
        SELF_INDEX.to_owned(),
        RawConfigValue::List(
            self_index
                .iter()
                .map(|index| RawConfigValue::Number(index.0.into()))
                .collect(),
        ),
    );
    raw.ensure_filament_variant_columns(count);
    raw.normalize_filament_values_to_variants();
    let (printer, process, options, _) = deserialize_config_values(raw.clone().into_object())
        .map_err(SliceError::InvalidInput)?
        .into_profile_parts();
    printer.apply_present(&mut composed.settings.printer);
    process.apply_present(&mut composed.settings.process);
    options.apply_present(&mut composed.settings.filament);
    composed.settings.project.preset.filament_self_index.0 = self_index;
    if !filaments.is_empty() {
        crate::profiles::set_filament_dev_options(raw, filaments.iter().map(Some), None)?;
    }
    Ok(())
}

fn prepare_old_variants(
    raw: &ProjectSettingsRaw,
    filaments: &[ProjectSettingsRaw],
    ownership: Vec<RawConfigValue>,
) -> Result<(ProjectSettingsRaw, Vec<usize>), SliceError> {
    let mut merged = ProjectSettingsRaw::default();
    // OrcaSlicer.cpp:3565–3570 precreates variant options except the name table.
    for &key in filament_options_with_variant() {
        let values = if raw.contains_key(key) {
            vector(raw, key)?
        } else if key != VARIANT && filaments.iter().any(|source| source.contains_key(key)) {
            let definition = option_definition(key).unwrap();
            decode_vector(definition.kind, definition.default_wire_value)?
        } else {
            continue;
        };
        merged.insert(key.to_owned(), RawConfigValue::List(values));
    }
    // OrcaSlicer.cpp:3516–3561: invalid ownership uses one column per filament.
    let count = filaments.len();
    let Some(widths) = old_variant_widths(&ownership, count) else {
        return Ok((merged, vec![1; count]));
    };
    merged.insert(SELF_INDEX.to_owned(), RawConfigValue::List(ownership));
    merged.normalize_filament_values_to_variants();
    merged.remove(SELF_INDEX);
    Ok((merged, widths))
}

fn old_variant_widths(ownership: &[RawConfigValue], count: usize) -> Option<Vec<usize>> {
    let mut widths = vec![0; count];
    let mut current = 0;
    for owner in ownership {
        let slot = owner.token()?.parse::<usize>().ok()?;
        if !(current..=current + 1).contains(&slot) {
            return None;
        }
        *widths.get_mut(slot.checked_sub(1)?)? += 1;
        current = slot;
    }
    (current == count).then_some(widths)
}

fn kept_variant_indices(
    merged: &mut ProjectSettingsRaw,
    source_variants: &[RawConfigValue],
    old: Range<usize>,
    count: usize,
) -> Result<Vec<Option<usize>>, SliceError> {
    // OrcaSlicer.cpp:3625–3648 fills missing names with Standard after normalization.
    let mut names = vector(merged, VARIANT)?;
    if names.len() < count {
        names.resize(count, RawConfigValue::Text(STANDARD.to_owned()));
        merged.insert(VARIANT.to_owned(), RawConfigValue::List(names.clone()));
    }
    let kept = source_variants
        .iter()
        .map(|name| {
            names
                .iter()
                .skip(old.start)
                .take(old.len())
                .position(|previous| previous == name)
                .map(|offset| old.start + offset)
        })
        .collect();
    Ok(kept)
}

fn splice_dense_variants(
    merged: &mut ProjectSettingsRaw,
    source: &ProjectSettingsRaw,
    key: &str,
    (old, kept, padded): (Range<usize>, &[Option<usize>], &[usize]),
) -> Result<(), SliceError> {
    let mut destination = vector(merged, key)?;
    let replacement = if source.contains_key(key) {
        let mut values = vector(source, key)?;
        if kept.is_empty() {
            let end = old.end.min(destination.len());
            let start = old.start.min(end);
            destination.splice(start..end, []);
            merged.insert(key.to_owned(), RawConfigValue::List(destination));
            return Ok(());
        }
        if key != VARIANT
            && (values.is_empty()
                || (option_definition(key)
                    .is_some_and(|definition| definition.kind != crate::OptionValueKind::Strings)
                    && matches!(values.first(), Some(RawConfigValue::Text(text)) if text.is_empty())))
        {
            return Ok(());
        }
        let first = values
            .first()
            .cloned()
            .unwrap_or_else(|| RawConfigValue::Text(String::new()));
        if destination.len() < old.end {
            let seed = destination
                .first()
                .cloned()
                .unwrap_or_else(|| first.clone());
            destination.resize(old.end, seed);
        }
        values.resize(kept.len(), first);
        values
    } else if destination.len() >= old.end {
        // OrcaSlicer.cpp:3775–3792 keeps matching old values, or the old first.
        padded
            .iter()
            .map(|&index| destination[index].clone())
            .collect()
    } else {
        return Ok(());
    };
    destination.splice(old, replacement);
    merged.insert(key.to_owned(), RawConfigValue::List(destination));
    Ok(())
}

pub(super) fn merge_sparse(
    composed: &mut ComposedProfile,
    raw: &mut ProjectSettingsRaw,
    filament_raws: &[ProjectSettingsRaw],
    (count, loaded): (usize, &[usize]),
) -> Result<(), SliceError> {
    let mut cardinality = vec![1; count];
    for (&slot, source) in loaded.iter().zip(filament_raws) {
        let start: usize = cardinality[..slot].iter().sum();
        let variants = vector(source, VARIANT)?.len().max(1);
        for (key, _) in source.entries() {
            // OrcaSlicer.cpp:3815–3825 only rebuilds these cross-filament options
            // when every slot supplies a configuration.
            if key.starts_with("filament_dev_") || key == "filament_ids" {
                continue;
            }
            merge_option(raw, source, key, (slot, count), (start, variants))?;
        }
        cardinality[slot] = variants;
    }
    let mut configs = vec![None; count];
    for (&slot, source) in loaded.iter().zip(filament_raws) {
        configs[slot] = Some(source);
    }
    crate::profiles::set_filament_dev_options(raw, configs.into_iter(), None)?;
    if let Some(RawConfigValue::List(dense)) = raw.get("inherits_group") {
        let mut grouped = vec![RawConfigValue::Text(String::new()); count + 2];
        grouped[0] = dense[0].clone();
        grouped[count + 1] = dense[dense.len() - 1].clone();
        for (index, &slot) in loaded.iter().enumerate() {
            grouped[slot + 1] = dense[index + 1].clone();
        }
        raw.insert("inherits_group".to_owned(), RawConfigValue::List(grouped));
    }
    let filament = deserialize_config_values(raw.clone().into_object())
        .map_err(SliceError::InvalidInput)?
        .resolve()
        .filament;
    composed.apply_sparse_filaments(filament, loaded, &cardinality);
    if loaded.len() == count {
        crate::profiles::set_filament_dev_options(raw, filament_raws.iter().map(Some), None)?;
    }
    Ok(())
}

fn merge_option(
    raw: &mut ProjectSettingsRaw,
    source: &ProjectSettingsRaw,
    key: &str,
    (slot, count): (usize, usize),
    (start, variants): (usize, usize),
) -> Result<(), SliceError> {
    let Some(definition) = option_definition(key) else {
        return Ok(());
    };
    let mut values = vector(source, key)?;
    let Some(first) = values.first().cloned() else {
        return Ok(());
    };
    let mut destination = vector(raw, key)?;
    if destination.is_empty() {
        destination = if key == VARIANT {
            vec![RawConfigValue::Text(STANDARD.to_owned()); count]
        } else {
            decode_vector(definition.kind, definition.default_wire_value)?
        };
    }
    let Some(seed) = destination.first().cloned() else {
        return Ok(());
    };
    if filament_options_with_variant().contains(&key) || key == VARIANT {
        // Config.hpp:542–581: replace the target variant interval;
        // growth before that interval uses the first destination value.
        destination.resize(destination.len().max(start + 1), seed);
        values.resize(variants, first);
        destination.splice(start..start + 1, values);
    } else {
        // Config.hpp:451–469: write only this index, growing from
        // the first current value rather than loading a preset.
        destination.resize(destination.len().max(slot + 1), seed);
        destination[slot] = first;
    }
    raw.insert(key.to_owned(), RawConfigValue::List(destination));
    Ok(())
}

fn is_skipped_non_variant(key: &str) -> bool {
    matches!(
        key,
        SELF_INDEX
            | VARIANT
            | "compatible_prints"
            | "compatible_printers"
            | "model_id"
            | "dev_model_name"
            | "filament_settings_id"
            | "filament_ids"
    ) || key.starts_with("filament_dev_")
        || filament_options_with_variant().contains(&key)
}

fn merge_non_variant_slot(
    raw: &mut ProjectSettingsRaw,
    source: &ProjectSettingsRaw,
    key: &str,
    slot: usize,
) -> Result<(), SliceError> {
    let Some(definition) = option_definition(key) else {
        return Ok(());
    };
    let values = vector(source, key)?;
    let Some(first) = values.first().cloned() else {
        return Ok(());
    };
    let mut destination = vector(raw, key)?;
    if destination.is_empty() {
        destination = decode_vector(definition.kind, definition.default_wire_value)?;
    }
    let Some(seed) = destination.first().cloned() else {
        return Ok(());
    };
    // Config.hpp:451-472: set_at(src, slot, 0) grows from element 0 and writes slot.
    destination.resize(destination.len().max(slot + 1), seed);
    destination[slot] = first;
    raw.insert(key.to_owned(), RawConfigValue::List(destination));
    Ok(())
}

fn vector(raw: &ProjectSettingsRaw, key: &str) -> Result<Vec<RawConfigValue>, SliceError> {
    match raw.get(key) {
        Some(RawConfigValue::List(values)) => Ok(values.clone()),
        Some(RawConfigValue::Text(token)) => {
            let definition = option_definition(key).unwrap();
            decode_vector(definition.kind, token)
        }
        _ => Ok(Vec::new()),
    }
}

fn decode_vector(
    kind: crate::OptionValueKind,
    token: &str,
) -> Result<Vec<RawConfigValue>, SliceError> {
    match decode(kind, token).map_err(SliceError::InvalidInput)? {
        RawConfigValue::List(values) => Ok(values),
        _ => Ok(Vec::new()),
    }
}
