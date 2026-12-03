//! Bounded admission of painted support facets on belts.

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
    let manual = options.support_type == ProcessSupportType::NormalManual;
    let paint = &source.volumes()[0].mesh().supported_facets;
    if paint.mapping.is_empty() {
        return !manual;
    }
    let settings = &resolved.views.full;
    let printer = &settings.printer.remaining;
    let supported_style = match (options.support_type, options.support_style) {
        (
            ProcessSupportType::NormalAuto | ProcessSupportType::NormalManual,
            ProcessSupportStyle::Grid,
        ) => true,
        (ProcessSupportType::TreeAuto, ProcessSupportStyle::Default) => {
            options.support_on_build_plate_only.0
        }
        _ => false,
    };
    if placements != 1
        || resolved.logical_filament_count != 1
        || resolved.usage.supported_used_filaments != [0]
        || printer.belt_slice_rotation != BeltRotationAxis::X
        || printer.belt_slice_rotation_angle.0 != 45.0
        || !supported_style
        || options.enforce_support_layers.0 != 0
        || brim::enabled(settings, options)
    {
        return false;
    }
    let states = paint.used_states();
    let admitted_states = match options.support_type {
        ProcessSupportType::NormalAuto | ProcessSupportType::NormalManual => states[1] || states[2],
        _ => states[2] && !states[1],
    };
    admitted_states && !states[3..].contains(&true)
}
