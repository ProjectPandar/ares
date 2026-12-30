use super::{FdmStore, PrimeTowerPrinted, ProjectFdmNormalizationKey, prime_tower_is_printed};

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

    let disable_tower = !prime_tower_is_printed(PrimeTowerPrinted {
        enable_prime_tower: true,
        timelapse_is_smooth: store.timelapse_is_smooth(),
        wrapping_detection_enabled: store.wrapping_detection_enabled(),
        print_sequence_is_by_object: store.print_sequence_is_by_object(),
        used_filaments,
        num_instances: num_objects,
        has_mixed_filament: store.has_mixed_filament(),
    });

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
