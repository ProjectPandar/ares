mod raw;
mod stage1;
mod stage2;

use std::fmt;

use super::ProjectSettings;
pub(crate) use raw::{FILAMENT_OVERRIDE_KEYS, normalize_fdm, raw_legacy_extruder};
pub(crate) use stage1::normalize_imported_extruder;

const SPIRAL_RETRACT: bool = false;
const SPIRAL_WALL_LOOPS: i32 = 1;
const SPIRAL_ALTERNATE_EXTRA_WALL: bool = false;
const SPIRAL_TOP_SHELL_LAYERS: i32 = 0;
const SPIRAL_SPARSE_INFILL_DENSITY: f64 = 0.0;

fn normalized_resolution(resolution: f64) -> f64 {
    resolution.max(0.001)
}

const FEATURE_FILAMENT_KEYS: [&str; 6] = [
    "sparse_infill_filament_id",
    "outer_wall_filament_id",
    "inner_wall_filament_id",
    "internal_solid_filament_id",
    "top_surface_filament_id",
    "bottom_surface_filament_id",
];

// PrintConfig.cpp:10350–10376 consumes the global selector before filling
// missing or zero feature selectors. Support selectors are not destinations.
fn legacy_extruder_assignments(
    extruder: Option<i32>,
    selectors: [Option<i32>; FEATURE_FILAMENT_KEYS.len()],
) -> [Option<i32>; FEATURE_FILAMENT_KEYS.len()] {
    selectors.map(|current| extruder.filter(|&id| id != 0 && current.unwrap_or_default() == 0))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ProjectFdmNormalizationKey {
    EnablePrimeTower,
    IndependentSupportLayerHeight,
}

impl AsRef<str> for ProjectFdmNormalizationKey {
    fn as_ref(&self) -> &str {
        match self {
            Self::EnablePrimeTower => "enable_prime_tower",
            Self::IndependentSupportLayerHeight => "independent_support_layer_height",
        }
    }
}

impl fmt::Display for ProjectFdmNormalizationKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_ref())
    }
}

pub(crate) fn normalize_fdm_1(settings: &mut ProjectSettings) {
    stage1::normalize(settings);
}

pub(crate) fn normalize_fdm_2(
    settings: &mut ProjectSettings,
    num_objects: usize,
    used_filaments: usize,
    has_mixed_filament: bool,
) -> Vec<ProjectFdmNormalizationKey> {
    stage2::normalize(settings, num_objects, used_filaments, has_mixed_filament)
}
