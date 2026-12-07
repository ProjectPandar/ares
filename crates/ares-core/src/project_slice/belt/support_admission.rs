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
    if count < 2 {
        return None;
    }
    let across = match axis {
        BeltRotationAxis::X => 0,
        BeltRotationAxis::Y => 1,
        _ => return None,
    };
    let mut placements = source
        .instances()
        .iter()
        .filter(|instance| instance.is_printable())
        .map(|instance| instance.transform());
    let first = placements.next()?;
    let local = first.without_xy_translation();
    let first = first.as_matrix();
    let along = 1 - across;
    let mut offsets = Vec::with_capacity(count);
    offsets.push(first[across][3]);
    for placement in placements {
        let matrix = placement.as_matrix();
        if placement.without_xy_translation() != local || matrix[along][3] != first[along][3] {
            return None;
        }
        offsets.push(matrix[across][3]);
    }
    if offsets.len() != count {
        return None;
    }
    offsets.sort_unstable_by(f64::total_cmp);
    offsets
        .windows(2)
        .all(|pair| pair[0] != pair[1])
        .then_some((local, across))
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
    admits_support_style(settings, object, annotation)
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
) -> bool {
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
            | ProcessSupportStyle::TreeStrong
            | ProcessSupportStyle::TreeHybrid,
        ) => object.support_on_build_plate_only.0,
        // Support/TreeSupport.cpp:2980–3029,2408–2524 retains model groups and
        // derives their contact bands when build-plate-only is disabled.
        (None, ProcessSupportType::TreeAuto, ProcessSupportStyle::TreeSlim) => true,
        _ => false,
    };
    let printer = &settings.printer.remaining;
    let (sin, cos) = back_transform::deg2rad(printer.belt_slice_rotation_angle.0).sin_cos();
    supported_style
        && (!object.enable_support.0 || (cos.abs() > EPSILON && (sin / cos).abs() >= EPSILON))
}
