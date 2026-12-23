//! Precise Seam warning masks, modifier usage and combined text
//! (`PreciseSeam.hpp:45-87`, `PreciseSeam.cpp:676-692,695-752,929-1036`,
//! `SeamPlacer.cpp:2215-2318`).

use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicBool, AtomicU32, Ordering},
};

use crate::project::PreciseSeamType;

use super::SegmentExtraction;

pub(in crate::project_slice) type ModifierKey = (usize, usize);

#[derive(Default)]
pub(super) struct ModifierUsage {
    checked: AtomicBool,
    reached: AtomicBool,
    fully_blocked: AtomicBool,
}

/// Shared across all objects of one print; workers only set flags.
pub(in crate::project_slice) struct PreciseSeamWarnings {
    multiple_intersections: AtomicU32,
    full_containment: AtomicU32,
    failed_types: AtomicU32,
    modifier_usage: BTreeMap<ModifierKey, ModifierUsage>,
}

impl PreciseSeamWarnings {
    pub(in crate::project_slice) fn new() -> Self {
        Self {
            multiple_intersections: AtomicU32::new(0),
            full_containment: AtomicU32::new(0),
            failed_types: AtomicU32::new(0),
            modifier_usage: BTreeMap::new(),
        }
    }

    pub(in crate::project_slice) fn register(&mut self, key: ModifierKey) {
        self.modifier_usage.entry(key).or_default();
    }

    pub(in crate::project_slice) fn has_object(&self, source: usize) -> bool {
        self.modifier_usage
            .keys()
            .any(|(key_source, _)| *key_source == source)
    }

    pub(super) fn record_extraction(
        &self,
        key: ModifierKey,
        mode: PreciseSeamType,
        extracted: &SegmentExtraction,
    ) {
        if !extracted.valid {
            return;
        }
        if extracted.discarded_fragments > 0 {
            mark(&self.failed_types, mode);
        }
        let Some(usage) = self.modifier_usage.get(&key) else {
            return;
        };
        set(&usage.checked);
        if !extracted.segments.is_empty()
            || extracted.full_containment
            || extracted.discarded_fragments > 0
        {
            set(&usage.reached);
        }
    }

    pub(super) fn mark_multiple_intersections(&self, mode: PreciseSeamType) {
        mark(&self.multiple_intersections, mode);
    }

    pub(super) fn mark_full_containment(&self, mode: PreciseSeamType) {
        mark(&self.full_containment, mode);
    }

    pub(super) fn mark_fully_blocked(&self, key: ModifierKey) {
        if let Some(usage) = self.modifier_usage.get(&key) {
            set(&usage.fully_blocked);
        }
    }

    pub(in crate::project_slice) fn warning_text(
        &self,
        modifiers: &[(ModifierKey, &str, &str)],
    ) -> Option<String> {
        let failed_types = self.failed_types.load(Ordering::Relaxed);
        let multiple = self.multiple_intersections.load(Ordering::Relaxed);
        let full = self.full_containment.load(Ordering::Relaxed);
        let mut parts = Vec::new();
        if failed_types != 0 {
            parts.push(format!(
                "failed to process some intersections ({})",
                type_list(failed_types)
            ));
        }
        if multiple != 0 {
            parts.push(format!(
                "multiple intersections with a perimeter, only one was used ({})",
                type_list(multiple)
            ));
        }
        if full != 0 {
            parts.push(format!(
                "a perimeter is fully inside a modifier, the modifier was not applied to it ({})",
                type_list(full)
            ));
        }
        let fully_blocked: Vec<&(ModifierKey, &str, &str)> = modifiers
            .iter()
            .filter(|(key, _, _)| {
                self.modifier_usage
                    .get(key)
                    .is_some_and(|usage| usage.fully_blocked.load(Ordering::Relaxed))
            })
            .collect();
        if let Some((_, name, object)) = fully_blocked.first() {
            let count = fully_blocked.len();
            let total = if count == 1 {
                String::new()
            } else {
                format!(" ({count} in total)")
            };
            parts.push(format!(
                "Seam Blocked modifier \"{name}\" of \"{object}\"{total} covers an entire perimeter"
            ));
        }
        let no_effect: Vec<&(ModifierKey, &str, &str)> = modifiers
            .iter()
            .filter(|(key, _, _)| {
                self.modifier_usage.get(key).is_some_and(|usage| {
                    usage.checked.load(Ordering::Relaxed) && !usage.reached.load(Ordering::Relaxed)
                })
            })
            .collect();
        if let Some((_, name, object)) = no_effect.first() {
            let count = no_effect.len();
            let total = if count == 1 {
                String::new()
            } else {
                format!(" ({count} in total)")
            };
            parts.push(format!(
                "modifier \"{name}\" of \"{object}\"{total} had no effect on the seam (it might not reach the centerline of the printed perimeter)"
            ));
        }
        if parts.is_empty() {
            return None;
        }
        Some(format!(
            "Precise Seam: {}. Seam placement may differ from expected.",
            parts.join("; ")
        ))
    }
}

fn type_bit(mode: PreciseSeamType) -> u32 {
    1 << match mode {
        PreciseSeamType::Center => 0,
        PreciseSeamType::Left => 1,
        PreciseSeamType::Right => 2,
        PreciseSeamType::Enforced => 3,
        PreciseSeamType::Blocked => 4,
        PreciseSeamType::Neutral => 5,
    }
}

fn mark(mask: &AtomicU32, mode: PreciseSeamType) {
    let bit = type_bit(mode);
    if mask.load(Ordering::Relaxed) & bit == 0 {
        mask.fetch_or(bit, Ordering::Relaxed);
    }
}

fn set(flag: &AtomicBool) {
    if !flag.load(Ordering::Relaxed) {
        flag.store(true, Ordering::Relaxed);
    }
}

fn type_list(mask: u32) -> String {
    const TYPES: [(PreciseSeamType, &str); 6] = [
        (PreciseSeamType::Center, "Seam Center"),
        (PreciseSeamType::Left, "Seam Left"),
        (PreciseSeamType::Right, "Seam Right"),
        (PreciseSeamType::Enforced, "Seam Enforced"),
        (PreciseSeamType::Blocked, "Seam Blocked"),
        (PreciseSeamType::Neutral, "Seam Neutral"),
    ];
    TYPES
        .into_iter()
        .filter(|(mode, _)| mask & type_bit(*mode) != 0)
        .map(|(_, name)| name)
        .collect::<Vec<_>>()
        .join(", ")
}
