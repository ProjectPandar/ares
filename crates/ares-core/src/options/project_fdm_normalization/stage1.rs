use super::{FdmStore, FeatureFilamentSelector};

/// `DynamicPrintConfig::normalize_fdm_1` (`PrintConfig.cpp:10426–10476`): legacy
/// extruder spread, spiral overrides, and the resolution floor. This is also the
/// first three blocks of the monolith `normalize_fdm`.
pub(super) fn normalize<S: FdmStore>(store: &mut S) {
    if let Some(extruder) = store.take_legacy_extruder().filter(|value| *value != 0) {
        for selector in FeatureFilamentSelector::ALL {
            if store.selector_is_default(selector) {
                store.set_selector(selector, extruder);
            }
        }
    }

    if store.spiral_mode() {
        store.clear_retract_when_changing_layer();
        store.clear_filament_retract_when_changing_layer();
        store.set_wall_loops(1);
        store.set_alternate_extra_wall(false);
        store.set_top_shell_layers(0);
        store.set_sparse_infill_density(0.0);
    }

    if let Some(resolution) = store.resolution() {
        let raised = resolution.max(0.001);
        if raised != resolution {
            store.set_resolution(raised);
        }
    }
}
