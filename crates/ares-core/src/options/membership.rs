//! Print option key membership of the object, part and height range tabs.
//!
//! The keys come from the existing typed override membership (`PrintObjectConfig` and
//! `PrintRegionConfig` fields) and `Preset::print_options` (`TabPrintModel::has_key`,
//! Tab.cpp:3967-3970), not from copied key lists.

use super::{ObjectOptionOverrides, RegionOptionOverrides};
use crate::profiles::is_print_option;

/// `TabPrintObject` keys: `PrintObjectConfig` and `PrintRegionConfig` print options.
pub fn object_accepts(key: &str) -> bool {
    is_print_option(key)
        && (ObjectOptionOverrides::accepts_key(key) || RegionOptionOverrides::accepts_key(key))
}

/// `TabPrintPart` keys: `PrintRegionConfig` print options. `small_support_perimeter_*`
/// moved from `PrintRegionConfig` to `PrintObjectConfig` in v2.5.5 (PrintConfig.hpp:1355-1356).
pub fn part_accepts(key: &str) -> bool {
    is_print_option(key)
        && key != "extruder"
        && !matches!(
            key,
            "small_support_perimeter_speed" | "small_support_perimeter_threshold"
        )
        && RegionOptionOverrides::accepts_key(key)
}

/// `TabPrintLayer` keys: `layer_height` plus the part keys (Tab.cpp:4362-4367).
pub fn layer_range_accepts(key: &str) -> bool {
    key == "layer_height" || part_accepts(key)
}
