use super::{EPSILON, back_transform, brim};
use crate::{
    BeltRotationAxis, ObjectOptions, ProcessSupportStyle, ProcessSupportType, ProjectObject,
    ProjectSettings, ProjectVolumeType, Transform3d,
};

pub(super) fn lateral_copies_frame(
    source: &ProjectObject,
    axis: BeltRotationAxis,
    count: usize,
) -> Option<(Transform3d, usize)> {
    let across = match axis {
        BeltRotationAxis::X => 0,
        BeltRotationAxis::Y => 1,
        _ => return None,
    };
    let (local, mut offsets) = copy_offsets(source, count)?;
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
    let Some((_, mut offsets)) = copy_offsets(source, count) else {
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

fn copy_offsets(source: &ProjectObject, count: usize) -> Option<(Transform3d, Vec<[f64; 2]>)> {
    if count < 2 {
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
    let Some((local, across)) = lateral_copies_frame(source, axis, 2) else {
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
    admits_support_style(settings, object, annotation, false)
        && source
            .volumes()
            .iter()
            .all(|volume| volume.mesh().supported_facets.mapping.is_empty())
        && (annotation.is_none() || !brim::enabled(settings, object))
}

pub(super) fn admits_support_style(
    settings: &ProjectSettings,
    object: &ObjectOptions,
    annotation: Option<ProjectVolumeType>,
    single_placement_and_slot: bool,
) -> bool {
    let printer = &settings.printer.remaining;
    let supported_style = match (annotation, object.support_type, object.support_style) {
        (Some(_), _, _) if !object.enable_support.0 => true,
        (
            Some(ProjectVolumeType::SupportBlocker),
            ProcessSupportType::NormalAuto,
            ProcessSupportStyle::Grid,
        )
        | (
            Some(ProjectVolumeType::SupportEnforcer),
            ProcessSupportType::NormalManual,
            ProcessSupportStyle::Grid,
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
            ProcessSupportStyle::Organic
            | ProcessSupportStyle::Default
            | ProcessSupportStyle::TreeStrong,
        ) => object.support_on_build_plate_only.0,
        // Support/TreeSupport.cpp:2980–3029,2408–2524 shares model groups and
        // contact bands between Slim and Hybrid when build-plate-only is disabled.
        (None, ProcessSupportType::TreeAuto, ProcessSupportStyle::TreeSlim) => true,
        (None, ProcessSupportType::TreeAuto, ProcessSupportStyle::TreeHybrid) => {
            object.support_on_build_plate_only.0
                || (single_placement_and_slot
                    && printer.belt_slice_rotation == BeltRotationAxis::X
                    && (printer.belt_slice_rotation_angle.0 - 30.0).abs() <= EPSILON)
        }
        _ => false,
    };
    let (sin, cos) = back_transform::deg2rad(printer.belt_slice_rotation_angle.0).sin_cos();
    supported_style
        && (!object.enable_support.0 || (cos.abs() > EPSILON && (sin / cos).abs() >= EPSILON))
}
