use crate::{Project, SliceError};

/// Reject a nonempty `post_process` array in the embedded 3MF config
/// before preset overlay (`OrcaSlicer.cpp:1800-1809`).
pub(crate) fn validate_post_process(project: &Project) -> Result<(), SliceError> {
    if project.documents().embedded_post_process_nonempty && project.documents().bbl_family_3mf {
        return Err(SliceError::PostProcessNotSupported);
    }
    Ok(())
}

/// Whether a raw settings document carries a nonempty embedded
/// `post_process` value (the `OrcaSlicer.cpp:1801-1807` gate predicate).
pub(crate) fn embedded_post_process_nonempty(
    raw: &crate::project::raw_settings::ProjectSettingsRaw,
) -> bool {
    let Some(value) = raw.get("post_process") else {
        return false;
    };
    match value {
        crate::project::raw_settings::RawConfigValue::List(items) => !items.is_empty(),
        crate::project::raw_settings::RawConfigValue::Text(text) => !text.is_empty(),
        _ => true,
    }
}
