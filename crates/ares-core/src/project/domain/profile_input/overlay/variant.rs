use std::ops::Range;

use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

use super::FilamentSlots;

/// Embedded variant segments in filament slot order (OrcaSlicer.cpp:3512-3561).
pub(super) struct SparseVariants<'a>(Vec<(Range<usize>, Option<&'a ProjectSettingsRaw>)>);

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
        Self(
            counts
                .into_iter()
                .enumerate()
                .map(|(slot, len)| {
                    let range = start..start + len;
                    start = range.end;
                    (range, slots.source(slot).map(|source| &loaded[source]))
                })
                .collect(),
        )
    }

    pub(super) fn values(&self, embedded: &ProjectSettingsRaw, key: &str) -> Vec<RawConfigValue> {
        let embedded = embedded.get(key);
        let mut values = Vec::new();
        for (segment, loaded) in &self.0 {
            let count = Self::variant_count(segment, *loaded);
            if let Some(value) = loaded.and_then(|raw| raw.get(key)) {
                values.extend(Self::expanded(value, 0..count));
                continue;
            }
            let first = values.first().cloned();
            Self::extend_embedded(&mut values, segment, embedded, first);
        }
        values
    }

    pub(super) fn self_index(&self) -> Vec<RawConfigValue> {
        self.0
            .iter()
            .enumerate()
            .flat_map(|(slot, (segment, loaded))| {
                let count = Self::variant_count(segment, *loaded);
                std::iter::repeat_n(RawConfigValue::Text((slot + 1).to_string()), count)
            })
            .collect()
    }

    fn variant_count(segment: &Range<usize>, loaded: Option<&ProjectSettingsRaw>) -> usize {
        loaded
            .and_then(|raw| raw.get("filament_extruder_variant"))
            .map_or_else(|| segment.len(), RawConfigValue::len)
    }

    fn expanded(
        value: &RawConfigValue,
        indices: Range<usize>,
    ) -> impl Iterator<Item = RawConfigValue> + '_ {
        indices.filter_map(move |index| value.element(index).or_else(|| value.element(0)).cloned())
    }

    fn extend_embedded(
        values: &mut Vec<RawConfigValue>,
        segment: &Range<usize>,
        embedded: Option<&RawConfigValue>,
        first: Option<RawConfigValue>,
    ) {
        // `get_at` falls back to the first value past a short or absent vector
        // (`Config.hpp:676-680`); earlier slots carry that first value after the
        // loaded vector replaces its slot.
        values.extend(segment.clone().filter_map(|index| {
            embedded
                .and_then(|value| value.element(index))
                .cloned()
                .or(first.clone())
                .or_else(|| embedded.and_then(|value| value.element(0)).cloned())
        }));
    }
}
