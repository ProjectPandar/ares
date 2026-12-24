use std::{borrow::Cow, ops::Range};

use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

use super::FilamentSlots;

/// Embedded variant segments in filament slot order (OrcaSlicer.cpp:3512-3561).
pub(super) struct SparseVariants<'a> {
    slots: Vec<(Range<usize>, Option<&'a ProjectSettingsRaw>)>,
    filament_count: usize,
}

struct Slot {
    start: usize,
    end: usize,
    count: usize,
}

impl<'a> SparseVariants<'a> {
    pub(super) fn new(
        embedded: &ProjectSettingsRaw,
        loaded: &'a [ProjectSettingsRaw],
        count: usize,
        slots: FilamentSlots<'_>,
    ) -> Self {
        let mut counts = vec![0; count];
        let ids = embedded
            .get("filament_self_index")
            .into_iter()
            .flat_map(|ids| (0..ids.len()).filter_map(|index| ids.element(index)));
        for id in ids {
            if let Some(slot_count) = id
                .token()
                .and_then(|token| token.parse::<usize>().ok())
                .and_then(|id| id.checked_sub(1))
                .and_then(|slot| counts.get_mut(slot))
            {
                *slot_count += 1;
            }
        }
        let mut start = 0;
        Self {
            slots: counts
                .into_iter()
                .enumerate()
                .map(|(slot, len)| {
                    let range = start..start + len;
                    start = range.end;
                    (range, slots.source(slot).map(|source| &loaded[source]))
                })
                .collect(),
            filament_count: count,
        }
    }

    pub(super) fn values(&self, embedded: &ProjectSettingsRaw, key: &str) -> Vec<RawConfigValue> {
        let mut variants = Self::raw_values(embedded.get("filament_extruder_variant"));
        if variants.len() < self.filament_count {
            // OrcaSlicer.cpp:3625-3634 pads the variant list before matching.
            variants.resize(
                self.filament_count,
                RawConfigValue::Text("Direct Drive Standard".to_owned()),
            );
        }
        let mut values = if key == "filament_extruder_variant" {
            variants.clone()
        } else {
            Self::raw_values(embedded.get(key))
        };
        let mut shift = 0isize;
        for (segment, loaded) in &self.slots {
            let old_count = segment.len();
            let count = Self::variant_count(segment, *loaded);
            let start = (segment.start as isize + shift) as usize;
            if let Some(loaded) = loaded {
                let slot = Slot {
                    start,
                    end: start + old_count,
                    count,
                };
                Self::apply_loaded_slot(&mut values, &mut variants, &slot, loaded, key);
            }
            // OrcaSlicer.cpp:3802-3808: later slots follow the variant count change.
            shift += count as isize - old_count as isize;
        }
        values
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
        slot: &Slot,
        loaded: &ProjectSettingsRaw,
        key: &str,
    ) {
        Self::apply_slot(values, slot, loaded, key, variants);
        Self::replace_present(variants, slot, &Self::variant_option(loaded));
    }

    fn variant_option(loaded: &ProjectSettingsRaw) -> Cow<'_, RawConfigValue> {
        match loaded.get("filament_extruder_variant") {
            Some(value) => Cow::Borrowed(value),
            None => Cow::Owned(RawConfigValue::Text("Direct Drive Standard".to_owned())),
        }
    }

    fn replace_present(values: &mut Vec<RawConfigValue>, slot: &Slot, value: &RawConfigValue) {
        let replacement = Self::expanded(value, 0..slot.count).collect::<Vec<_>>();
        let Some(first) = replacement.first().cloned() else {
            return;
        };
        if values.len() < slot.end {
            // Config.hpp:687-715: a non-empty destination keeps its own front value.
            let pad = values.first().cloned().unwrap_or(first);
            values.resize(slot.end, pad);
        }
        let start = slot.start.min(values.len());
        let end = slot.end.min(values.len());
        values.splice(start..end, replacement);
    }

    fn apply_slot(
        values: &mut Vec<RawConfigValue>,
        slot: &Slot,
        loaded: &ProjectSettingsRaw,
        key: &str,
        variants: &[RawConfigValue],
    ) {
        if let Some(value) = loaded.get(key) {
            Self::replace_present(values, slot, value);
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
        slot: &Slot,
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
        self.slots
            .iter()
            .enumerate()
            .flat_map(|(slot, (segment, loaded))| {
                let count = Self::variant_count(segment, *loaded);
                std::iter::repeat_n(RawConfigValue::Text((slot + 1).to_string()), count)
            })
            .collect()
    }

    fn variant_count(segment: &Range<usize>, loaded: Option<&ProjectSettingsRaw>) -> usize {
        match loaded {
            Some(raw) => Self::variant_option(raw).len(),
            None => segment.len(),
        }
    }

    fn expanded(
        value: &RawConfigValue,
        indices: Range<usize>,
    ) -> impl Iterator<Item = RawConfigValue> + '_ {
        indices.filter_map(move |index| value.element(index).or_else(|| value.element(0)).cloned())
    }
}
