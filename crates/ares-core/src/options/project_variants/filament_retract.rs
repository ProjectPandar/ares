//! Filament variant selection of the retract overrides (`PrintConfig.cpp:97-122`).

use crate::options::ProjectSettings;

use super::filament_select::select_filament_default;

pub(super) fn materialize(
    settings: &mut ProjectSettings,
    source: &ProjectSettings,
    defaults: &ProjectSettings,
    indices: &[usize],
) {
    select_filament_default(
        &mut settings
            .filament
            .retract_overrides
            .filament_deretraction_speed,
        &source
            .filament
            .retract_overrides
            .filament_deretraction_speed,
        defaults
            .filament
            .retract_overrides
            .filament_deretraction_speed
            .first(),
        indices,
    );
    select_filament_default(
        &mut settings
            .filament
            .retract_overrides
            .filament_long_retractions_when_cut,
        &source
            .filament
            .retract_overrides
            .filament_long_retractions_when_cut,
        defaults
            .filament
            .retract_overrides
            .filament_long_retractions_when_cut
            .first(),
        indices,
    );
    select_filament_default(
        &mut settings
            .filament
            .retract_overrides
            .filament_retract_after_wipe,
        &source
            .filament
            .retract_overrides
            .filament_retract_after_wipe,
        defaults
            .filament
            .retract_overrides
            .filament_retract_after_wipe
            .first(),
        indices,
    );
    select_filament_default(
        &mut settings
            .filament
            .retract_overrides
            .filament_retract_before_wipe,
        &source
            .filament
            .retract_overrides
            .filament_retract_before_wipe,
        defaults
            .filament
            .retract_overrides
            .filament_retract_before_wipe
            .first(),
        indices,
    );
    select_filament_default(
        &mut settings
            .filament
            .retract_overrides
            .filament_retract_lift_above,
        &source
            .filament
            .retract_overrides
            .filament_retract_lift_above,
        defaults
            .filament
            .retract_overrides
            .filament_retract_lift_above
            .first(),
        indices,
    );
    select_filament_default(
        &mut settings
            .filament
            .retract_overrides
            .filament_retract_lift_below,
        &source
            .filament
            .retract_overrides
            .filament_retract_lift_below,
        defaults
            .filament
            .retract_overrides
            .filament_retract_lift_below
            .first(),
        indices,
    );
    select_filament_default(
        &mut settings
            .filament
            .retract_overrides
            .filament_retract_lift_enforce,
        &source
            .filament
            .retract_overrides
            .filament_retract_lift_enforce,
        defaults
            .filament
            .retract_overrides
            .filament_retract_lift_enforce
            .first(),
        indices,
    );
    select_filament_default(
        &mut settings
            .filament
            .retract_overrides
            .filament_retract_restart_extra,
        &source
            .filament
            .retract_overrides
            .filament_retract_restart_extra,
        defaults
            .filament
            .retract_overrides
            .filament_retract_restart_extra
            .first(),
        indices,
    );
    select_filament_default(
        &mut settings
            .filament
            .retract_overrides
            .filament_retract_when_changing_layer,
        &source
            .filament
            .retract_overrides
            .filament_retract_when_changing_layer,
        defaults
            .filament
            .retract_overrides
            .filament_retract_when_changing_layer
            .first(),
        indices,
    );
    select_filament_default(
        &mut settings
            .filament
            .retract_overrides
            .filament_retraction_distances_when_cut,
        &source
            .filament
            .retract_overrides
            .filament_retraction_distances_when_cut,
        defaults
            .filament
            .retract_overrides
            .filament_retraction_distances_when_cut
            .first(),
        indices,
    );
    select_filament_default(
        &mut settings
            .filament
            .retract_overrides
            .filament_retraction_length,
        &source.filament.retract_overrides.filament_retraction_length,
        defaults
            .filament
            .retract_overrides
            .filament_retraction_length
            .first(),
        indices,
    );
    select_filament_default(
        &mut settings
            .filament
            .retract_overrides
            .filament_retraction_minimum_travel,
        &source
            .filament
            .retract_overrides
            .filament_retraction_minimum_travel,
        defaults
            .filament
            .retract_overrides
            .filament_retraction_minimum_travel
            .first(),
        indices,
    );
    select_filament_default(
        &mut settings
            .filament
            .retract_overrides
            .filament_retraction_speed,
        &source.filament.retract_overrides.filament_retraction_speed,
        defaults
            .filament
            .retract_overrides
            .filament_retraction_speed
            .first(),
        indices,
    );
    select_filament_default(
        &mut settings.filament.retract_overrides.filament_wipe,
        &source.filament.retract_overrides.filament_wipe,
        defaults.filament.retract_overrides.filament_wipe.first(),
        indices,
    );
    select_filament_default(
        &mut settings.filament.retract_overrides.filament_wipe_distance,
        &source.filament.retract_overrides.filament_wipe_distance,
        defaults
            .filament
            .retract_overrides
            .filament_wipe_distance
            .first(),
        indices,
    );
    select_filament_default(
        &mut settings.filament.retract_overrides.filament_z_hop,
        &source.filament.retract_overrides.filament_z_hop,
        defaults.filament.retract_overrides.filament_z_hop.first(),
        indices,
    );
    select_filament_default(
        &mut settings.filament.retract_overrides.filament_z_hop_types,
        &source.filament.retract_overrides.filament_z_hop_types,
        defaults
            .filament
            .retract_overrides
            .filament_z_hop_types
            .first(),
        indices,
    );
    select_filament_default(
        &mut settings
            .filament
            .retract_overrides
            .filament_retract_length_toolchange,
        &source
            .filament
            .retract_overrides
            .filament_retract_length_toolchange,
        defaults
            .filament
            .retract_overrides
            .filament_retract_length_toolchange
            .first(),
        indices,
    );
    select_filament_default(
        &mut settings
            .filament
            .retract_overrides
            .filament_retract_restart_extra_toolchange,
        &source
            .filament
            .retract_overrides
            .filament_retract_restart_extra_toolchange,
        defaults
            .filament
            .retract_overrides
            .filament_retract_restart_extra_toolchange
            .first(),
        indices,
    );
}
