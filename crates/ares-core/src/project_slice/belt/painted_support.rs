//! Bounded admission of painted support facets on belts.

use super::{
    brim,
    support_admission::{admits_distinct_xy_copies, lateral_copies_frame},
};
use crate::{
    BeltRotationAxis, ProcessSupportStyle, ProcessSupportType, ProjectObject,
    project::effective_config::types::{BoundedResolvedProjectConfig, ResolvedProjectObject},
};

pub(super) fn admits(
    resolved: &BoundedResolvedProjectConfig,
    owner: &ResolvedProjectObject,
    source: &ProjectObject,
    placements: usize,
    support_brim: bool,
) -> bool {
    let options = &owner.object;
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
    if resolved.logical_filament_count != 1
        || resolved.usage.supported_used_filaments != [0]
        || printer.belt_slice_rotation != BeltRotationAxis::X
        || printer.belt_slice_rotation_angle.0 != 45.0
        || !supported_style
        || options.enforce_support_layers.0 != 0
    {
        return false;
    }
    let states = paint.used_states();
    let blocker_only = states[2] && !states[1];
    let automatic_grid = mode == (ProcessSupportType::NormalAuto, ProcessSupportStyle::Grid);
    // PrintApply.cpp:1953–1959 separates belt copies before facet projection in PrintObject.cpp:5494–5519.
    // Support/SupportMaterial.cpp:1741–1762 adds contacts from projected enforcers.
    let with_brim = brim::enabled(settings, options);
    let placements_allowed = placements == 1
        || (owner.print_objects.len() == placements
            && automatic_grid
            && if blocker_only && !with_brim {
                admits_distinct_xy_copies(source, placements)
            } else {
                lateral_copies_frame(source, printer.belt_slice_rotation, placements).is_some()
            });
    // BeltBrim.cpp:423–430,561–595 clips the brim against the installed support fills.
    let brim_allowed = !with_brim || (support_brim && automatic_grid && blocker_only);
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
        _ => blocker_only,
    };
    placements_allowed && brim_allowed && admitted_states && !states[3..].contains(&true)
}
