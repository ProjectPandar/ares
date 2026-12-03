//! Bounded admission of painted Grid support blockers on belts.

use super::brim;
use crate::{
    BeltRotationAxis, ObjectOptions, ProcessSupportStyle, ProcessSupportType, ProjectObject,
    project::effective_config::types::BoundedResolvedProjectConfig,
};

pub(super) fn admits(
    resolved: &BoundedResolvedProjectConfig,
    options: &ObjectOptions,
    source: &ProjectObject,
    placements: usize,
) -> bool {
    let paint = &source.volumes()[0].mesh().supported_facets;
    if paint.mapping.is_empty() {
        return true;
    }
    let settings = &resolved.views.full;
    let printer = &settings.printer.remaining;
    if placements != 1
        || resolved.logical_filament_count != 1
        || resolved.usage.supported_used_filaments != [0]
        || printer.belt_slice_rotation != BeltRotationAxis::X
        || printer.belt_slice_rotation_angle.0 != 45.0
        || options.support_type != ProcessSupportType::NormalAuto
        || options.support_style != ProcessSupportStyle::Grid
        || options.enforce_support_layers.0 != 0
        || brim::enabled(settings, options)
    {
        return false;
    }
    let states = paint.used_states();
    states[2] && !states[1] && !states[3..].contains(&true)
}
