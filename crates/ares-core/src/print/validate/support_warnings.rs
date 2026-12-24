//! `Print.cpp:2629-2665`: support base-pattern and enforcer warnings.

use crate::{ObjectRef, ValidationWarning};
use crate::{
    ProcessSupportBasePattern, ProcessSupportStyle, ProcessSupportType, Project, ProjectVolumeType,
    SliceError,
    project::{
        effective_config::types::BoundedResolvedProjectConfig, facets_annotation::strict_facets,
    },
};

const ORGANIC_TWO_WALLS: &str =
    "For Organic supports, two walls are supported only with the Hollow/Default base pattern.";
const LIGHTNING_FALLBACK: &str = "The Lightning base pattern is not supported by this support type; Rectilinear will be used instead.";
const HOLLOW_FALLBACK: &str = "The Hollow base pattern is not supported by this support type; Rectilinear will be used instead.";
const SUPPORT_ENFORCERS: &str =
    "Support enforcers are used but support is not enabled. Please enable support.";

fn is_tree(kind: ProcessSupportType) -> bool {
    matches!(
        kind,
        ProcessSupportType::TreeAuto | ProcessSupportType::TreeManual
    )
}

fn push_repeated(
    out: &mut Vec<ValidationWarning>,
    copies: usize,
    text: &'static str,
    key: &'static str,
) {
    for _ in 0..copies {
        out.push(ValidationWarning::from_check(text, Some(key), None));
    }
}

fn non_tree_warnings(options: &crate::ObjectOptions, copies: usize) -> Vec<ValidationWarning> {
    let message = match options.support_base_pattern {
        ProcessSupportBasePattern::Lightning => Some(LIGHTNING_FALLBACK),
        ProcessSupportBasePattern::Hollow => Some(HOLLOW_FALLBACK),
        _ => None,
    };
    let mut out = Vec::new();
    if let Some(message) = message {
        for _ in 0..copies {
            out.push(ValidationWarning::from_check(
                message,
                Some("support_base_pattern"),
                None,
            ));
        }
    }
    out
}

fn support_material_warnings(
    options: &crate::ObjectOptions,
    copies: usize,
) -> Vec<ValidationWarning> {
    let mut out = Vec::new();
    let has_support = options.enable_support.0 || options.enforce_support_layers.0 > 0;
    if !has_support && options.raft_layers.0 <= 0 {
        return out;
    }
    if !is_tree(options.support_type) {
        return non_tree_warnings(options, copies);
    }
    if !matches!(
        options.support_style,
        ProcessSupportStyle::Organic | ProcessSupportStyle::Default
    ) {
        return out;
    }
    if options.tree_support_wall_count.0 > 1
        && !matches!(
            options.support_base_pattern,
            ProcessSupportBasePattern::Default | ProcessSupportBasePattern::Hollow
        )
    {
        push_repeated(&mut out, copies, ORGANIC_TWO_WALLS, "support_base_pattern");
    }
    if options.support_base_pattern == ProcessSupportBasePattern::Lightning {
        push_repeated(&mut out, copies, LIGHTNING_FALLBACK, "support_base_pattern");
    }
    out
}

fn has_enforcer(source: &crate::ProjectObject) -> bool {
    source.volumes().iter().any(|volume| {
        volume.volume_type() == ProjectVolumeType::SupportEnforcer
            || (volume.volume_type() == ProjectVolumeType::ModelPart
                && !volume.mesh().supported_facets.mapping.is_empty()
                && strict_facets(volume.mesh(), 1).is_ok_and(|facets| !facets.triangles.is_empty()))
    })
}

pub(super) fn warnings(
    project: &Project,
    resolved: &BoundedResolvedProjectConfig,
) -> Result<Vec<ValidationWarning>, SliceError> {
    let mut out = Vec::new();
    for object in resolved
        .objects
        .iter()
        .filter(|object| !object.print_objects.is_empty())
    {
        let source = &project.objects()[object.source_object_index];
        let copies = object.print_objects.len();
        out.extend(support_material_warnings(&object.object, copies));
        if object.object.enable_support.0 || object.object.enforce_support_layers.0 > 0 {
            continue;
        }
        if has_enforcer(source) {
            for _ in 0..copies {
                out.push(ValidationWarning::from_check(
                    SUPPORT_ENFORCERS,
                    None,
                    Some(ObjectRef::from_object(source)),
                ));
            }
        }
    }
    Ok(out)
}
