use std::ops::Range;

use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

use super::FilamentSlots;

const DEFAULT_VARIANT: &str = "Direct Drive Standard";

struct Slot<'a> {
    old: Range<usize>,
    old_variants: Vec<String>,
    loaded: Option<&'a ProjectSettingsRaw>,
    loaded_variants: Vec<String>,
    count: usize,
}

/// Per-slot variant layout from `OrcaSlicer.cpp:3512-3561,3836-3845`.
pub(super) struct SparseVariants<'a> {
    slots: Vec<Slot<'a>>,
    trailing: Range<usize>,
    length: usize,
}

impl<'a> SparseVariants<'a> {
    pub(super) fn new(
        embedded: &ProjectSettingsRaw,
        loaded: &'a [ProjectSettingsRaw],
        filament_count: usize,
        slots: FilamentSlots<'_>,
    ) -> Self {
        let old_variants = variant_strings(embedded.get("filament_extruder_variant"));
        let (starts, counts, total) = variant_ranges(embedded, filament_count);
        let mut entries = Vec::with_capacity(filament_count);
        let mut new_total = 0;
        for slot in 0..filament_count {
            let old = starts[slot]..starts[slot] + counts[slot];
            let loaded = slots.source(slot).map(|source| &loaded[source]);
            let loaded_variants = loaded.map_or_else(
                || vec![DEFAULT_VARIANT.to_owned()],
                |raw| variant_strings(raw.get("filament_extruder_variant")),
            );
            let count = loaded.map_or(counts[slot], |raw| {
                raw.get("filament_extruder_variant")
                    .map_or(1, RawConfigValue::len)
            });
            let old_variants = old
                .clone()
                .map(|index| {
                    old_variants
                        .get(index)
                        .cloned()
                        .unwrap_or_else(|| DEFAULT_VARIANT.to_owned())
                })
                .collect();
            new_total += count;
            entries.push(Slot {
                old,
                old_variants,
                loaded,
                loaded_variants,
                count,
            });
        }
        let old_len = old_variants.len().max(total);
        let trailing = total..old_len;
        let length = new_total + trailing.len();
        Self {
            slots: entries,
            trailing,
            length,
        }
    }

    pub(super) fn values(
        &self,
        embedded: &ProjectSettingsRaw,
        key: &str,
    ) -> Result<Vec<RawConfigValue>, crate::SliceError> {
        let embedded_value = embedded.get(key);
        let default = crate::profiles::filament_definition_default(key)?
            .expect("variant option has a definition default")
            .element(0)
            .cloned()
            .expect("variant definition default has an element");
        // `PrintConfig.cpp:11408-11409`: normalization only expands a present
        // self-index whose maximum is below its own length.
        let expands_defaults = embedded
            .get("filament_self_index")
            .map(|value| {
                let ids: Vec<i32> = (0..value.len())
                    .filter_map(|index| value.element(index))
                    .filter_map(|entry| entry.token()?.parse::<i32>().ok())
                    .collect();
                let max = ids.iter().copied().max().unwrap_or(0);
                max > 0 && max < ids.len() as i32
            })
            .unwrap_or(false);
        let mut values = Vec::new();
        for slot in &self.slots {
            let slot_values = match slot.loaded {
                Some(loaded) => match loaded.get(key) {
                    Some(value) => Self::expanded(value, 0..slot.count).collect(),
                    None => kept_values(slot, embedded_value, &default, expands_defaults),
                },
                None => existing_values(slot, embedded_value, &default, expands_defaults),
            };
            values.extend(slot_values);
        }
        if let Some(embedded_value) = embedded_value {
            values.extend(
                self.trailing
                    .clone()
                    .filter_map(|index| embedded_value.element(index).cloned()),
            );
        }
        values.truncate(self.length);
        while embedded_value.is_none() && expands_defaults && values.len() < self.length {
            values.push(default.clone());
        }
        Ok(values)
    }

    pub(super) fn self_index(&self) -> Vec<RawConfigValue> {
        let mut indices = vec![RawConfigValue::Text("1".to_owned()); self.length];
        let mut cursor = 0;
        for (slot, entry) in self.slots.iter().enumerate() {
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

fn existing_values(
    slot: &Slot<'_>,
    embedded: Option<&RawConfigValue>,
    default: &RawConfigValue,
    expands_defaults: bool,
) -> Vec<RawConfigValue> {
    match embedded {
        Some(embedded) => slot
            .old
            .clone()
            .filter_map(|index| embedded.element(index).cloned())
            .collect(),
        None if expands_defaults => vec![default.clone(); slot.old.len()],
        None => Vec::new(),
    }
}

fn kept_values(
    slot: &Slot<'_>,
    embedded: Option<&RawConfigValue>,
    default: &RawConfigValue,
    expands_defaults: bool,
) -> Vec<RawConfigValue> {
    let Some(embedded_value) = embedded else {
        return if expands_defaults {
            vec![default.clone(); slot.count]
        } else {
            Vec::new()
        };
    };
    // `Config.hpp:687-712`: a shorter existing vector repeats its own first
    // element, not the definition default, and a loaded filament without the
    // key leaves the embedded slot untouched.
    if embedded_value.len() < slot.old.end {
        return slot
            .old
            .clone()
            .filter_map(|index| embedded_value.element(index).cloned())
            .collect();
    }
    let first = embedded_value
        .element(slot.old.start)
        .cloned()
        .expect("embedded value covers the old variant range");
    let mut kept = Vec::with_capacity(slot.count);
    for variant in slot.loaded_variants.iter().take(slot.count) {
        let value = slot
            .old_variants
            .iter()
            .position(|old| old == variant)
            .and_then(|index| embedded_value.element(slot.old.start + index))
            .cloned()
            .unwrap_or_else(|| first.clone());
        kept.push(value);
    }
    kept.resize(slot.count, first);
    kept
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
