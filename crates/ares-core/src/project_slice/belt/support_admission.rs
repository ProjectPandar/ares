use super::brim;
use crate::{
    BeltRotationAxis, ObjectOptions, ProcessPrintSequence, ProcessSupportStyle, ProcessSupportType,
    ProjectObject, ProjectSettings, ProjectVolumeType, Transform3d,
    project::effective_config::types::{BoundedResolvedProjectConfig, ResolvedProjectObject},
    project_slice::support_material::resolve_style,
};

pub(super) fn tree_support_layouts(
    resolved: &BoundedResolvedProjectConfig,
    owner: &ResolvedProjectObject,
    source: &ProjectObject,
    placements: usize,
) -> (bool, bool) {
    let options = &owner.object;
    let settings = &resolved.views.full;
    let printer = &settings.printer.remaining;
    let slots = resolved.logical_filament_count;
    let uses_first_filament = resolved.usage.supported_used_filaments == [0];
    let lateral_tree_layout = || {
        options.support_type == ProcessSupportType::TreeAuto
            && settings.process.print.print_sequence == ProcessPrintSequence::ByLayer
            && slots == 1
            && uses_first_filament
            && owner.print_objects.len() == placements
            && (lateral_placement_frame(source, printer.belt_slice_rotation, placements).is_some()
                || admits_distinct_xy_copies(source, placements))
    };
    let hybrid_single_landing = placements == 1 && (slots == 1 || slots == 2);
    let hybrid_landing = hybrid_single_landing
        || (options.support_style == ProcessSupportStyle::TreeHybrid
            && !options.support_on_build_plate_only.0
            && lateral_tree_layout());
    let organic_layout = resolve_style(options.support_type, options.support_style)
        == ProcessSupportStyle::Organic
        && lateral_tree_layout();
    (hybrid_landing, organic_layout)
}

pub(super) fn lateral_placement_frame(
    source: &ProjectObject,
    axis: BeltRotationAxis,
    count: usize,
) -> Option<(Transform3d, usize)> {
    let across = match axis {
        BeltRotationAxis::X => 0,
        BeltRotationAxis::Y => 1,
        _ => return None,
    };
    let (local, mut offsets) = placement_offsets(source, count)?;
    let along = 1 - across;
    if offsets[1..].iter().any(|xy| xy[along] != offsets[0][along]) {
        return None;
    }
    offsets.sort_unstable_by(|a, b| a[across].total_cmp(&b[across]));
    offsets
        .windows(2)
        .all(|pair| pair[0][across] != pair[1][across])
        .then_some((local, across))
}

pub(super) fn admits_distinct_xy_copies(source: &ProjectObject, count: usize) -> bool {
    if count < 2 {
        return false;
    }
    let Some((_, mut offsets)) = placement_offsets(source, count) else {
        return false;
    };
    // Sort signed zeros as one coordinate so equal offsets are adjacent.
    for coordinate in offsets.iter_mut().flatten() {
        if *coordinate == 0.0 {
            *coordinate = 0.0;
        }
    }
    offsets.sort_unstable_by(|a, b| a[0].total_cmp(&b[0]).then_with(|| a[1].total_cmp(&b[1])));
    offsets.windows(2).all(|pair| pair[0] != pair[1])
}

fn placement_offsets(source: &ProjectObject, count: usize) -> Option<(Transform3d, Vec<[f64; 2]>)> {
    if count == 0 {
        return None;
    }
    let mut placements = source
        .instances()
        .iter()
        .filter(|instance| instance.is_printable())
        .map(|instance| instance.transform());
    let first = placements.next()?;
    let local = first.without_xy_translation();
    let mut offsets = Vec::with_capacity(count);
    let first = first.as_matrix();
    offsets.push([first[0][3], first[1][3]]);
    for placement in placements {
        if placement.without_xy_translation() != local {
            return None;
        }
        let matrix = placement.as_matrix();
        offsets.push([matrix[0][3], matrix[1][3]]);
    }
    (offsets.len() == count).then_some((local, offsets))
}

pub(super) fn admits_lateral_enforcer_pair(source: &ProjectObject, axis: BeltRotationAxis) -> bool {
    let Some((local, across)) = lateral_placement_frame(source, axis, 2) else {
        return false;
    };
    // Disjoint lateral intervals prove separation without changing volume slicing.
    let mut bounds = source
        .volumes()
        .iter()
        .filter(|volume| {
            volume.volume_type() == ProjectVolumeType::SupportEnforcer
                && !volume.mesh().triangles().is_empty()
        })
        .map(|volume| {
            let transform = local.then(volume.transform());
            volume.mesh().vertices().iter().fold(
                (f64::INFINITY, f64::NEG_INFINITY),
                |(lower, upper), &vertex| {
                    let point = transform.transform_point(vertex);
                    let lateral = [point.x, point.y][across];
                    (lower.min(lateral), upper.max(lateral))
                },
            )
        });
    let (Some((lo_a, hi_a)), Some((lo_b, hi_b))) = (bounds.next(), bounds.next()) else {
        return false;
    };
    hi_a < lo_b || hi_b < lo_a
}

pub(super) fn admits_support(
    settings: &ProjectSettings,
    object: &ObjectOptions,
    source: &ProjectObject,
    annotation: Option<ProjectVolumeType>,
) -> bool {
    if annotation.is_some() && (object.enforce_support_layers.0 != 0 || object.raft_layers.0 != 0) {
        return false;
    }
    admits_support_style(object, annotation, false, false)
        && source
            .volumes()
            .iter()
            .all(|volume| volume.mesh().supported_facets.mapping.is_empty())
        // BeltBrim.cpp:403-448 clips belt brim against installed enforcer support fills.
        && (annotation != Some(ProjectVolumeType::SupportBlocker)
            || !brim::has_belt_brim(settings, object))
}

pub(super) fn admits_support_style(
    object: &ObjectOptions,
    annotation: Option<ProjectVolumeType>,
    hybrid_landing_layout: bool,
    organic_layout: bool,
) -> bool {
    match (annotation, object.support_type, object.support_style) {
        (Some(_), _, _) if !object.enable_support.0 => true,
        (None, ProcessSupportType::TreeAuto, _) if organic_layout => true,
        // Support/SupportMaterial.cpp:923-936,1592-1597 subtracts blockers for Grid/Snug.
        (
            Some(ProjectVolumeType::SupportBlocker),
            ProcessSupportType::NormalAuto,
            ProcessSupportStyle::Grid | ProcessSupportStyle::Default | ProcessSupportStyle::Snug,
        )
        | (
            Some(ProjectVolumeType::SupportEnforcer),
            ProcessSupportType::NormalManual,
            ProcessSupportStyle::Grid,
        )
        | (
            Some(ProjectVolumeType::SupportEnforcer),
            ProcessSupportType::TreeManual,
            ProcessSupportStyle::Organic | ProcessSupportStyle::Default,
        )
        | (
            None,
            ProcessSupportType::NormalAuto,
            ProcessSupportStyle::Grid | ProcessSupportStyle::Default | ProcessSupportStyle::Snug,
        ) => true,
        // Support/TreeSupport.cpp:1901–1955 dispatches both tree generators on belts.
        (
            None,
            ProcessSupportType::TreeAuto,
            ProcessSupportStyle::Organic | ProcessSupportStyle::Default,
        ) => object.support_on_build_plate_only.0,
        // Support/TreeSupport.cpp:2980–3029,2408–2524 shares model groups and
        // contact bands across Slim, Strong, and Hybrid when build-plate-only is disabled.
        (
            None,
            ProcessSupportType::TreeAuto,
            ProcessSupportStyle::TreeSlim | ProcessSupportStyle::TreeStrong,
        ) => true,
        (None, ProcessSupportType::TreeAuto, ProcessSupportStyle::TreeHybrid) => {
            object.support_on_build_plate_only.0 || hybrid_landing_layout
        }
        _ => false,
    }
}
