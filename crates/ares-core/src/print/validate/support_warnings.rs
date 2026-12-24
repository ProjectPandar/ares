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

fn support_messages(options: &crate::ObjectOptions) -> Vec<(&'static str, &'static str)> {
    let has_support = options.enable_support.0 || options.enforce_support_layers.0 > 0;
    if !has_support && options.raft_layers.0 <= 0 {
        return Vec::new();
    }
    let mut messages = Vec::new();
    if !is_tree(options.support_type) {
        match options.support_base_pattern {
            ProcessSupportBasePattern::Lightning => {
                messages.push((LIGHTNING_FALLBACK, "support_base_pattern"));
            }
            ProcessSupportBasePattern::Hollow => {
                messages.push((HOLLOW_FALLBACK, "support_base_pattern"));
            }
            _ => {}
        }
        return messages;
    }
    if !matches!(
        options.support_style,
        ProcessSupportStyle::Organic | ProcessSupportStyle::Default
    ) {
        return messages;
    }
    if options.tree_support_wall_count.0 > 1
        && !matches!(
            options.support_base_pattern,
            ProcessSupportBasePattern::Default | ProcessSupportBasePattern::Hollow
        )
    {
        messages.push((ORGANIC_TWO_WALLS, "support_base_pattern"));
    }
    if options.support_base_pattern == ProcessSupportBasePattern::Lightning {
        messages.push((LIGHTNING_FALLBACK, "support_base_pattern"));
    }
    messages
}

fn has_enforcer(source: &crate::ProjectObject) -> Result<bool, SliceError> {
    for volume in source.volumes() {
        if volume.volume_type() == ProjectVolumeType::SupportEnforcer {
            return Ok(true);
        }
        if volume.volume_type() == ProjectVolumeType::ModelPart
            && !volume.mesh().supported_facets.mapping.is_empty()
            && !strict_facets(volume.mesh(), 1)?.triangles.is_empty()
        {
            return Ok(true);
        }
    }
    Ok(false)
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
        let messages = support_messages(&object.object);
        let has_support =
            object.object.enable_support.0 || object.object.enforce_support_layers.0 > 0;
        let enforcer = if has_support {
            false
        } else {
            has_enforcer(source)?
        };
        for _ in 0..object.print_objects.len() {
            for &(text, key) in &messages {
                out.push(ValidationWarning::from_check(text, Some(key), None));
            }
            if enforcer {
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
