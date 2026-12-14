use super::{FdmStore, ProjectFdmNormalizationKey};

/// `DynamicPrintConfig::normalize_fdm_2` (`PrintConfig.cpp:10478–10539`): the
/// prime-tower block. With no used filaments the whole block is inert, which is
/// how the export route's monolith call reaches it.
pub(super) fn normalize<S: FdmStore>(
    store: &mut S,
    num_objects: usize,
    used_filaments: usize,
) -> Vec<ProjectFdmNormalizationKey> {
    if used_filaments == 0 {
        return Vec::new();
    }

    let disable_tower = !store.timelapse_is_smooth()
        && !store.wrapping_detection_enabled()
        && ((used_filaments == 1 && !store.has_mixed_filament())
            || (store.print_sequence_is_by_object() && num_objects > 1));

    if disable_tower && store.enable_prime_tower() {
        store.set_enable_prime_tower(false);
        return vec![ProjectFdmNormalizationKey::EnablePrimeTower];
    }

    if store.enable_prime_tower() && store.independent_support_layer_height() {
        store.set_independent_support_layer_height(false);
        return vec![ProjectFdmNormalizationKey::IndependentSupportLayerHeight];
    }

    Vec::new()
}
