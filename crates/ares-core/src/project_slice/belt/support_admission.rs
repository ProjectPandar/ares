use super::{EPSILON, back_transform, brim};
use crate::{
    ObjectOptions, ProcessSupportStyle, ProcessSupportType, ProjectObject, ProjectSettings,
    ProjectVolumeType,
};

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
