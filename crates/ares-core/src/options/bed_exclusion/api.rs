use crate::DynamicPrintConfig;
use crate::geometry::{CoordinateScale, Polygon};
use crate::options::BedExcludeVolumeMode;

use super::{Inputs, append_volume_regions, get_bed_excluded_regions_at};

const EPSILON: f64 = 1.0e-4;

/// `is_valid_bed_exclude_volumes_string` (`PrintConfig.cpp:14298-14317`).
pub fn is_valid_bed_exclude_volumes_string(value: &str, printable_height: f64) -> bool {
    if value.is_empty() {
        return true;
    }
    let mut found_nonempty = false;
    for spec in value
        .split(['|', '\n'])
        .map(str::trim)
        .filter(|spec| !spec.is_empty())
    {
        found_nonempty = true;
        let mut parsed = Vec::new();
        append_volume_regions(
            &mut parsed,
            spec,
            printable_height.max(0.0),
            CoordinateScale::Normal,
        );
        if parsed.len() != 1 {
            return false;
        }
    }
    found_nonempty
}

/// `has_bed_exclude_volumes(const DynamicPrintConfig&)` (`PrintConfig.cpp:14346-14355`).
pub fn has_bed_exclude_volumes(config: &DynamicPrintConfig) -> bool {
    Inputs::read(config, CoordinateScale::Normal).collision_volumes_configured()
}

/// `active_bed_exclude_volume_mode(const DynamicPrintConfig&)` (`PrintConfig.cpp:14364-14369`).
pub fn active_bed_exclude_volume_mode(config: &DynamicPrintConfig) -> BedExcludeVolumeMode {
    let inputs = Inputs::read(config, CoordinateScale::Normal);
    if inputs.collision_volumes_configured() {
        inputs.mode
    } else {
        BedExcludeVolumeMode::Shared
    }
}

/// `get_bed_excluded_area(const PrintConfig&)` (`PrintConfig.cpp:14347-14363`).
pub(crate) fn get_bed_excluded_area_at(
    config: &DynamicPrintConfig,
    scale: CoordinateScale,
) -> Vec<Polygon> {
    get_bed_excluded_regions_at(config, scale)
        .into_iter()
        .filter(|region| (!region.has_z_range || region.z_min <= EPSILON) && region.z_max > EPSILON)
        .map(|region| region.polygon)
        .collect()
}
