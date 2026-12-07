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
    let mode = (options.support_type, options.support_style);
    let supported_style = match mode {
        (
            ProcessSupportType::NormalAuto | ProcessSupportType::NormalManual,
            ProcessSupportStyle::Grid,
        ) => true,
        // Support/SupportMaterial.cpp:1592–1597 subtracts blockers before Snug extraction (923–936).
        (
            ProcessSupportType::NormalAuto | ProcessSupportType::NormalManual,
            ProcessSupportStyle::Snug,
        ) => true,
        // Support/TreeSupport.cpp:1174–1178,1254–1260 projects and subtracts blockers.
        // Support/TreeSupport3D.cpp:3527–3541 uses the same detector for Organic.
        (
            ProcessSupportType::TreeAuto,
            ProcessSupportStyle::Default
            | ProcessSupportStyle::TreeSlim
            | ProcessSupportStyle::TreeStrong
            | ProcessSupportStyle::TreeHybrid
            | ProcessSupportStyle::Organic,
        ) => options.support_on_build_plate_only.0,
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
    let admitted_states = match mode {
        (
            ProcessSupportType::NormalAuto | ProcessSupportType::NormalManual,
            ProcessSupportStyle::Grid,
        ) => states[1] || states[2],
        // Support/SupportMaterial.cpp:2195–2202 collects paint for both modes.
        // Blocker subtraction (1589–1597) is separate from enforcer contacts (1741–1762).
        (
            ProcessSupportType::NormalAuto | ProcessSupportType::NormalManual,
            ProcessSupportStyle::Snug,
        ) => states[1] || states[2],
        _ => states[2] && !states[1],
    };
    admitted_states && !states[3..].contains(&true)
}
