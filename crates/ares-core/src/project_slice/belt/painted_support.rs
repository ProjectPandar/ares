//! Bounded admission of painted support facets on belts.

use super::{
    brim,
    support_admission::{admits_distinct_xy_copies, lateral_placement_frame},
};
use crate::{
    BeltRotationAxis, ProcessSupportStyle, ProcessSupportType, ProjectObject,
    project::effective_config::types::{BoundedResolvedProjectConfig, ResolvedProjectObject},
};

pub(super) struct Layout {
    pub placements: usize,
    pub support_brim: bool,
    pub organic_layout: bool,
}

pub(super) fn admits(
    resolved: &BoundedResolvedProjectConfig,
    owner: &ResolvedProjectObject,
    source: &ProjectObject,
    Layout {
        placements,
        support_brim,
        organic_layout,
    }: Layout,
) -> bool {
    let options = &owner.object;
    let manual = options.support_type == ProcessSupportType::NormalManual;
    let paint = &source.volumes()[0].mesh().supported_facets;
    if paint.mapping.is_empty() {
        return !manual
            || matches!(
                options.support_style,
                ProcessSupportStyle::Default
                    | ProcessSupportStyle::Grid
                    | ProcessSupportStyle::Snug
            );
    }
    let settings = &resolved.views.full;
    let printer = &settings.printer.remaining;
    let mode = (options.support_type, options.support_style);
    let automatic_hybrid = mode
        == (
            ProcessSupportType::TreeAuto,
            ProcessSupportStyle::TreeHybrid,
        );

    let supported_style = match mode {
        _ if organic_layout => true,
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
        ) => options.support_on_build_plate_only.0 || automatic_hybrid,
        _ => false,
    };
    if !supported_style {
        return false;
    }
    let states = paint.used_states();
    if states[3..].contains(&true) {
        return false;
    }
    let blocker_only = states[2] && !states[1];
    let automatic_grid = mode == (ProcessSupportType::NormalAuto, ProcessSupportStyle::Grid);
    let with_brim = brim::has_belt_brim(settings, options);
    let enforce_layers = options.enforce_support_layers.0;
    match printer.belt_slice_rotation {
        BeltRotationAxis::X if enforce_layers == 0 => {}
        BeltRotationAxis::X | BeltRotationAxis::Y => {
            let automatic_snug =
                mode == (ProcessSupportType::NormalAuto, ProcessSupportStyle::Snug);
            return enforce_layers >= 0
                && placements == 1
                && (automatic_grid || automatic_snug)
                && blocker_only
                && !with_brim;
        }
        BeltRotationAxis::None | BeltRotationAxis::Z => return false,
    }
    // PrintApply.cpp:1953–1959 separates belt copies before facet projection in PrintObject.cpp:5494–5519.
    // Support/TreeSupport.cpp:1901–1910 generates tree support per placement object with no slot-count condition.
    // Support/SupportMaterial.cpp:1741–1762 adds contacts from projected enforcers.
    let placements_allowed = placements == 1
        || organic_layout
        || (owner.print_objects.len() == placements
            && ((automatic_grid && admits_distinct_xy_copies(source, placements))
                || (automatic_hybrid
                    && lateral_placement_frame(source, printer.belt_slice_rotation, placements)
                        .is_some())
                || (blocker_only
                    && mode == (ProcessSupportType::TreeAuto, ProcessSupportStyle::Default)
                    && options.support_on_build_plate_only.0
                    && lateral_placement_frame(source, printer.belt_slice_rotation, placements)
                        .is_some())));
    // BeltBrim.cpp:423–430,561–595 clips the brim against the installed support fills.
    let brim_allowed = !with_brim || (support_brim && automatic_grid);
    let admitted_states = match mode {
        _ if organic_layout => states[1] || states[2],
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
        // TreeSupport.cpp:1275–1282 appends enforcer overhangs before tree generation.
        (
            ProcessSupportType::TreeAuto,
            ProcessSupportStyle::Organic | ProcessSupportStyle::TreeHybrid,
        ) => states[1] || states[2],
        _ => blocker_only,
    };
    placements_allowed && brim_allowed && admitted_states
}
