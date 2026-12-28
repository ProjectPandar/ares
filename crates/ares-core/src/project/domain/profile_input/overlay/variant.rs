use std::{borrow::Cow, ops::Range};

use crate::{
    SliceError,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

use super::FilamentSlots;

const DEFAULT_VARIANT: &str = "Direct Drive Standard";
/// Native v2.5.0 reads `old_start_indice[slot]` past a one-entry vector when
/// `--load-filaments` names more files than the project embeds; the official
/// binary's out-of-bounds read yields slot 21840 for the second file.
const NATIVE_OVERFLOW_START: usize = 21840;

struct Slot<'a> {
    old: Range<usize>,
    loaded: Option<&'a ProjectSettingsRaw>,
    count: usize,
}

/// Per-slot variant layout from `OrcaSlicer.cpp:3512-3561,3836-3845`.
pub(super) struct SparseVariants<'a> {
    slots: Vec<Slot<'a>>,
    embedded_slots: usize,
    old_total: usize,
    length: usize,
}

struct SlotRange {
    start: usize,
    end: usize,
    count: usize,
}

impl<'a> SparseVariants<'a> {
    pub(super) fn new(
        embedded: &ProjectSettingsRaw,
        loaded: &'a [ProjectSettingsRaw],
        filament_count: usize,
        slots: FilamentSlots<'_>,
    ) -> Self {
        let old_len = variant_strings(embedded.get("filament_extruder_variant")).len();
        let (starts, counts, total) = variant_ranges(embedded, filament_count);
        let mut entries = Vec::with_capacity(filament_count);
        let mut new_total = 0;
        let mut max_end = 0;
        for slot in 0..filament_count {
            let old = starts[slot]..starts[slot] + counts[slot];
            let loaded = slots.source(slot).map(|source| &loaded[source]);
            let count = loaded.map_or(counts[slot], |raw| {
                raw.get("filament_extruder_variant")
                    .map_or(1, RawConfigValue::len)
            });
            new_total += count;
            max_end = max_end.max(old.end);
            entries.push(Slot { old, loaded, count });
        }
        let mut overflow_start = NATIVE_OVERFLOW_START;
        for (source, raw) in loaded.iter().enumerate() {
            if slots.target(source) < filament_count {
                continue;
            }
            let count = raw
                .get("filament_extruder_variant")
                .map_or(1, RawConfigValue::len);
            let old = overflow_start..overflow_start + count;
            overflow_start += count;
            max_end = max_end.max(old.end);
            entries.push(Slot {
                old,
                loaded: Some(raw),
                count,
            });
        }
        let length = (new_total + old_len.max(total).saturating_sub(total)).max(max_end);
        Self {
            slots: entries,
            embedded_slots: filament_count,
            old_total: total,
            length,
        }
    }

    pub(super) fn values(
        &self,
        embedded: &ProjectSettingsRaw,
        key: &str,
    ) -> Result<Vec<RawConfigValue>, SliceError> {
        let mut variants = Self::raw_values(embedded.get("filament_extruder_variant"));
        if variants.len() < self.embedded_slots {
            variants.resize(
                self.embedded_slots,
                RawConfigValue::Text(DEFAULT_VARIANT.to_owned()),
            );
        }
        self.normalize_to_variants(&mut variants);
        // `OrcaSlicer.cpp:3565-3570`: create absent per-variant keys from `PrintConfigDef`
        // defaults and lay all per-variant options out one value per variant before replacing
        // loaded slots.
        let mut values = if key == "filament_extruder_variant" {
            variants.clone()
        } else if let Some(embedded_value) = embedded.get(key) {
            Self::raw_values(Some(embedded_value))
        } else {
            Self::raw_values(crate::profiles::filament_definition_default_value(key)?.as_ref())
        };
        self.normalize_to_variants(&mut values);
        let mut shift = 0isize;
        for slot in &self.slots {
            let old_count = slot.old.len();
            let start = (slot.old.start as isize + shift) as usize;
            if let Some(loaded) = slot.loaded {
                let range = SlotRange {
                    start,
                    end: start + old_count,
                    count: slot.count,
                };
                Self::apply_loaded_slot(&mut values, &mut variants, &range, loaded, key);
            }
            shift += slot.count as isize - old_count as isize;
        }
        values.truncate(self.length);
        Ok(values)
    }

    /// `PrintConfig.cpp:11402-11428` (`normalize_filament_values_to_variants`).
    fn normalize_to_variants(&self, values: &mut Vec<RawConfigValue>) {
        let filament_count = self.embedded_slots;
        if filament_count == 0 || filament_count >= self.old_total {
            return;
        }
        if values.len() == 1 {
            *values = vec![values[0].clone(); self.old_total];
        } else if values.len() == filament_count {
            let mut expanded = Vec::with_capacity(self.old_total);
            for (value, slot) in values.iter().zip(&self.slots) {
                expanded.extend(std::iter::repeat_n(value.clone(), slot.old.len()));
            }
            *values = expanded;
        }
    }

    fn raw_values(value: Option<&RawConfigValue>) -> Vec<RawConfigValue> {
        value
            .map(|value| {
                (0..value.len())
                    .filter_map(|index| value.element(index).cloned())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn apply_loaded_slot(
        values: &mut Vec<RawConfigValue>,
        variants: &mut Vec<RawConfigValue>,
        slot: &SlotRange,
        loaded: &ProjectSettingsRaw,
        key: &str,
    ) {
        Self::apply_slot(values, slot, loaded, key, variants);
        Self::replace_present(variants, slot, &Self::variant_option(loaded));
    }

    fn variant_option(loaded: &ProjectSettingsRaw) -> Cow<'_, RawConfigValue> {
        match loaded.get("filament_extruder_variant") {
            Some(value) => Cow::Borrowed(value),
            None => Cow::Owned(RawConfigValue::Text(DEFAULT_VARIANT.to_owned())),
        }
    }

    fn replace_present(values: &mut Vec<RawConfigValue>, slot: &SlotRange, value: &RawConfigValue) {
        let replacement = Self::expanded(value, 0..slot.count).collect::<Vec<_>>();
        let Some(first) = replacement.first().cloned() else {
            return;
        };
        if values.len() < slot.end {
            let pad = values.first().cloned().unwrap_or(first);
            values.resize(slot.end, pad);
        }
        let start = slot.start.min(values.len());
        let end = slot.end.min(values.len());
        values.splice(start..end, replacement);
    }

    fn apply_slot(
        values: &mut Vec<RawConfigValue>,
        slot: &SlotRange,
        loaded: &ProjectSettingsRaw,
        key: &str,
        variants: &[RawConfigValue],
    ) {
        if let Some(value) = loaded.get(key) {
            let fallback;
            let effective = if value.len() == 0
                && matches!(
                    key,
                    "filament_retract_lift_enforce" | "filament_z_hop_types"
                )
                && let Some(definition) = crate::options::registry::option_definition(key)
            {
                fallback = RawConfigValue::List(vec![RawConfigValue::Text(
                    definition.default_value.to_owned(),
                )]);
                &fallback
            } else {
                value
            };
            Self::replace_present(values, slot, effective);
            return;
        }
        if values.len() < slot.end {
            return;
        }
        let old = values[slot.start..slot.end].to_vec();
        let Some(first) = old.first().cloned() else {
            return;
        };
        let variant_option = Self::variant_option(loaded);
        let new_variants = Self::raw_values(Some(&variant_option));
        let replacement = (0..slot.count)
            .map(|index| {
                Self::matched(variants, slot, &new_variants, index)
                    .and_then(|relative| old.get(relative).cloned())
                    .unwrap_or_else(|| first.clone())
            })
            .collect::<Vec<_>>();
        values.splice(slot.start..slot.end, replacement);
    }

    fn matched(
        variants: &[RawConfigValue],
        slot: &SlotRange,
        new_variants: &[RawConfigValue],
        index: usize,
    ) -> Option<usize> {
        let variant = new_variants.get(index)?;
        let end = slot.end.min(variants.len());
        if slot.start >= end {
            return None;
        }
        variants
            .get(slot.start..end)?
            .iter()
            .position(|old| old == variant)
    }

    pub(super) fn self_index(&self) -> Vec<RawConfigValue> {
        let mut indices = vec![RawConfigValue::Text("1".to_owned()); self.length];
        let mut cursor = 0;
        for (slot, entry) in self.slots.iter().take(self.embedded_slots).enumerate() {
            let end = (cursor + entry.count).min(indices.len());
            indices[cursor..end].fill_with(|| RawConfigValue::Text((slot + 1).to_string()));
            cursor += entry.count;
        }
        indices
    }

    fn expanded(
        value: &RawConfigValue,
        indices: Range<usize>,
    ) -> impl Iterator<Item = RawConfigValue> + '_ {
        indices.filter_map(move |index| value.element(index).or_else(|| value.element(0)).cloned())
    }
}

fn variant_ranges(
    embedded: &ProjectSettingsRaw,
    filament_count: usize,
) -> (Vec<usize>, Vec<usize>, usize) {
    let mut ids = embedded
        .get("filament_self_index")
        .into_iter()
        .flat_map(|ids| (0..ids.len()).filter_map(|index| ids.element(index)))
        .filter_map(|value| value.token()?.parse::<i32>().ok())
        .collect::<Vec<_>>();
    let max = ids.iter().copied().max().unwrap_or(0);
    let min = ids.iter().copied().min().unwrap_or(1);
    let valid = ids.len() >= filament_count && max == filament_count as i32 && min >= 1;
    if !valid {
        ids = (1..=filament_count as i32).collect();
    }
    let mut starts = vec![0usize; filament_count];
    let mut counts = vec![1usize; filament_count];
    let mut current = 0i32;
    let mut group = 0usize;
    for (index, &id) in ids.iter().enumerate() {
        let opens = id > current;
        if opens {
            current = id;
        }
        if opens && group < filament_count {
            starts[group] = index;
            counts[group] = 1;
        }
        if !opens && group > 0 {
            counts[group - 1] += 1;
        }
        if opens {
            group += 1;
        }
    }
    let total = starts
        .iter()
        .zip(&counts)
        .map(|(start, count)| start + count)
        .max()
        .unwrap_or(0);
    (starts, counts, total)
}

fn variant_strings(value: Option<&RawConfigValue>) -> Vec<String> {
    let Some(value) = value else {
        return vec![DEFAULT_VARIANT.to_owned()];
    };
    (0..value.len())
        .map(|index| {
            value
                .element(index)
                .and_then(RawConfigValue::token)
                .unwrap_or_else(|| DEFAULT_VARIANT.to_owned())
        })
        .collect()
}

pub(super) fn try_default_value(key: &str) -> Option<RawConfigValue> {
    let definition = crate::options::registry::option_definition(key)?;
    let decoded =
        crate::options::json_deserialize::decode(definition.kind, definition.default_wire_value)
            .ok()?;
    match decoded {
        RawConfigValue::List(values) => values.into_iter().next(),
        value => Some(value),
    }
}
