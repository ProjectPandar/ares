mod raw_store;
mod stage1;
mod stage2;
mod typed_store;

use std::fmt;

use super::{ProjectSettings, scalar_int_prefix};
use crate::project::raw_settings::ProjectSettingsRaw;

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

/// One feature filament selector, in the order `normalize_fdm` spreads to them
/// (`PrintConfig.cpp:10354–10362`).
#[derive(Clone, Copy)]
pub(super) enum FeatureFilamentSelector {
    SparseInfill,
    OuterWall,
    InnerWall,
    InternalSolid,
    TopSurface,
    BottomSurface,
}

impl FeatureFilamentSelector {
    pub(super) const ALL: [Self; 6] = [
        Self::SparseInfill,
        Self::OuterWall,
        Self::InnerWall,
        Self::InternalSolid,
        Self::TopSurface,
        Self::BottomSurface,
    ];
}

/// Storage access for the single `normalize_fdm` port. Upstream runs one function on
/// one string-keyed config type; Ares keeps the typed slice config and the raw
/// document map, so the adapters project each onto the keys the algorithm touches.
/// Generic over the adapter, so both routes reach the same branches with no
/// conversion round-trip.
pub(super) trait FdmStore {
    fn take_legacy_extruder(&mut self) -> Option<i32>;
    fn selector_is_default(&self, selector: FeatureFilamentSelector) -> bool;
    fn set_selector(&mut self, selector: FeatureFilamentSelector, extruder: i32);
    fn spiral_mode(&self) -> bool;
    fn clear_retract_when_changing_layer(&mut self);
    fn clear_filament_retract_when_changing_layer(&mut self);
    fn set_wall_loops(&mut self, loops: i32);
    fn set_alternate_extra_wall(&mut self, value: bool);
    fn set_top_shell_layers(&mut self, layers: i32);
    fn set_sparse_infill_density(&mut self, percent: f64);
    fn resolution(&self) -> Option<f64>;
    fn set_resolution(&mut self, value: f64);
    fn enable_prime_tower(&self) -> bool;
    fn set_enable_prime_tower(&mut self, value: bool);
    fn independent_support_layer_height(&self) -> bool;
    fn set_independent_support_layer_height(&mut self, value: bool);
    fn timelapse_is_smooth(&self) -> bool;
    fn wrapping_detection_enabled(&self) -> bool;
    fn print_sequence_is_by_object(&self) -> bool;
    fn has_mixed_filament(&self) -> bool;
}

pub(crate) fn normalize_fdm_1(settings: &mut ProjectSettings, raw: &ProjectSettingsRaw) {
    let mut store = typed_store::TypedStore::new(settings, global_extruder(raw), false);
    stage1::normalize(&mut store);
}

/// The legacy global `extruder` key has no typed field; it is read from the
/// raw project map, like the mixed-filament flags at the call site.
fn global_extruder(raw: &ProjectSettingsRaw) -> Option<i32> {
    raw.get("extruder")
        .and_then(|value| value.token())
        .and_then(|token| scalar_int_prefix(&token)?.parse::<i32>().ok())
        .filter(|extruder| *extruder != 0)
}

/// `prime_tower_is_printed` (`GCode/WipeTowerEstimate.cpp:40-62`) and the
/// `normalize_fdm_2` prime-tower predicate (`PrintConfig.cpp:10478-10539`):
/// one rule shared by the slicer normalization and the plate's placement check.
pub(crate) struct PrimeTowerPrinted {
    pub(crate) enable_prime_tower: bool,
    pub(crate) timelapse_is_smooth: bool,
    pub(crate) wrapping_detection_enabled: bool,
    pub(crate) print_sequence_is_by_object: bool,
    pub(crate) used_filaments: usize,
    pub(crate) num_instances: usize,
    pub(crate) has_mixed_filament: bool,
}

pub(crate) fn prime_tower_is_printed(input: PrimeTowerPrinted) -> bool {
    let PrimeTowerPrinted {
        enable_prime_tower,
        timelapse_is_smooth,
        wrapping_detection_enabled,
        print_sequence_is_by_object,
        used_filaments,
        num_instances,
        has_mixed_filament,
    } = input;
    if !enable_prime_tower {
        return false;
    }
    if used_filaments == 0 {
        return true;
    }
    !(!timelapse_is_smooth
        && !wrapping_detection_enabled
        && ((used_filaments == 1 && !has_mixed_filament)
            || (print_sequence_is_by_object && num_instances > 1)))
}

pub(crate) fn normalize_fdm_2(
    settings: &mut ProjectSettings,
    num_objects: usize,
    used_filaments: usize,
    has_mixed_filament: bool,
) -> Vec<ProjectFdmNormalizationKey> {
    let mut store = typed_store::TypedStore::new(settings, None, has_mixed_filament);
    stage2::normalize(&mut store, num_objects, used_filaments)
}

/// The monolith `DynamicPrintConfig::normalize_fdm` (`PrintConfig.cpp:10348–10423`)
/// bound the way the load/export route calls it: the header default
/// `used_filaments = 0` (`PrintConfig.hpp:933`), which leaves the prime-tower
/// block inert while the shared first-stage branches run.
pub(crate) fn normalize_fdm(raw: &mut ProjectSettingsRaw) {
    let mut store = raw_store::RawStore::new(raw);
    stage1::normalize(&mut store);
    let _ = stage2::normalize(&mut store, 0, 0);
}
